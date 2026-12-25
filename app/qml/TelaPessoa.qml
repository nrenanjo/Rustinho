import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Cadastro de cliente ou fornecedor: uma tela só, em faixas.
FocusScope {
    id: tela
    readonly property var janela: ApplicationWindow.window
    property string pessoaId: ""
    property string papel: "cliente"
    property var ficha: null
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: nova ? (papel === "fornecedor" ? "Novo fornecedor" : "Novo cliente")
                                              : ficha && ficha.nome ? ficha.nome
                                              : papel === "fornecedor" ? "Fornecedor" : "Cliente"
    // FALHA-04: chave deste salvar (nova ao abrir e depois de salvar: o
    // próximo salvar já é uma alteração do mesmo cadastro).
    property string chave: Api.novaChave()
    property var ufs: []
    property alias alterado: comparacao.alterado
    RascunhoDaTela.ComparacaoDaFicha { id: comparacao }
    property bool carregando: true
    // R2 (REC-1 / REC-2): retrato único do cadastro de pessoa e indicador honesto de rascunho guardado.
    property var rascunhoRecuperado: null
    // T081 F5: a ficha (no formato do `coletar()`) como estava quando o rascunho começou; vai junto no retrato.
    property var fichaBase: null
    // T081 F3: rascunho retomado → a guia acende no que falta; vindo dos Rascunhos → salvar volta para lá.
    property bool guiarAoAbrir: false
    property bool voltarAoConcluir: false
    property string trabalhoDesativadoId: ""
    property alias rascunhoId: comparacao.rascunhoId
    property alias rascunhoStatus: comparacao.rascunhoStatus
    property alias rascunhoFalhou: comparacao.rascunhoFalhou
    readonly property bool nova: !ficha || ficha.id === ""
    readonly property bool juridica: tipoJ.checked

    ListModel { id: veiculos }

    function carregar() {
        chave = Api.novaChave()
        carregando = true
        const c = Api.chamar("config_ler")
        if (c.ok)
            ufs = [""].concat(c.dados.ufs)
        const r = pessoaId ? Api.chamar("pessoa_abrir", { id: pessoaId }) : Api.chamar("pessoa_nova", { papel: papel })
        if (!r.ok) {
            janela.avisar(r.erro, "erro")
            janela.voltar()
            return
        }
        preencher(r.dados)
        if (rascunhoRecuperado && rascunhoRecuperado.estado) {
            const rec = rascunhoRecuperado
            rascunhoRecuperado = null
            rascunhoId = rec.resumo ? (rec.resumo.id || "") : ""
            const status = rec.resumo && rec.resumo.atualizadoTexto ? ("Rascunho retomado (" + rec.resumo.atualizadoTexto + ")") : "Rascunho retomado"
            const est = rec.estado
            const anotada = est.ficha && typeof est.ficha === "object" ? est.ficha : null
            // T081 F5: com a base guardada, o que mudou só no cadastro fica; o que mudou nos dois, a pessoa escolhe.
            // Pessoa NOVA (sem pessoaId) não tem cadastro para comparar: a ficha anotada volta como está.
            const m = pessoaId && anotada && est.base && typeof est.base === "object"
                    ? janela.mesclarRascunho(est.base, anotada, fichaBase) : null
            if (m && m.conflitos.length > 0) {
                carregando = false
                janela.escolherDoRascunho(m.conflitos.map(c => ({
                    chave: c.chave, rotulo: rotuloDoCampo(c.chave),
                    agora: textoDoCampo(c.chave, c.agora), anotado: textoDoCampo(c.chave, c.anotado)
                })), escolhas => {
                    for (const c of m.conflitos)
                        m.ficha[c.chave] = escolhas[c.chave] === "agora" ? c.agora : c.anotado
                    restaurarRetrato(Object.assign({}, est, { ficha: m.ficha }))
                    rascunhoStatus = alterado ? status : ""
                    Qt.callLater(() => {
                        if (!janela.iniciarValidacaoProgressiva(tela, tela.pendenciasDeValidacao))
                            documento.focarNoFim()
                    })
                }, () => janela.voltar())
                return
            }
            restaurarRetrato(m ? Object.assign({}, est, { ficha: m.ficha }) : est)
            guiarAoAbrir = true
            rascunhoStatus = alterado ? status : ""
        }
        carregando = false
    }

    // T081 F5: o nome de cada campo do `coletar()` na escolha do rascunho, e o valor em texto.
    function rotuloDoCampo(k) {
        const nomes = {
            codigo: "Código", cliente: "Cliente", fornecedor: "Fornecedor", tipo: "Pessoa física ou empresa",
            nome: "Nome", fantasia: "Nome fantasia", documento: "CPF ou CNPJ", ie: "Inscrição estadual",
            indicadorIe: "Isento de inscrição estadual", telefone: "Telefone", celular: "Celular", email: "E-mail",
            cep: "CEP", logradouro: "Endereço", numero: "Número", complemento: "Complemento", bairro: "Bairro",
            municipio: "Município", municipioIbge: "Código do município", uf: "Estado",
            limiteCredito: "Limite de crédito", diaVencimento: "Dia de vencimento", observacoes: "Observações",
            ativo: "Ativo", veiculos: "Veículos"
        }
        return nomes[k] || k
    }
    function textoDoCampo(k, v) {
        if (v === undefined || v === null || v === "")
            return "(vazio)"
        if (typeof v === "boolean")
            return v ? "Sim" : "Não"
        if (k === "tipo")
            return v === "J" ? "Empresa" : "Pessoa física"
        if (k === "indicadorIe")
            return v === 2 ? "Sim" : "Não"
        if (k === "veiculos" && Array.isArray(v))
            return v.map(x => [x.placa, x.descricao].filter(y => y).join(" ")).join("\n") || "(vazio)"
        return String(v)
    }

    function coletarRetrato() {
        return {
            ficha: coletar(),
            base: fichaBase,
            papel: papel,
            rolagemY: rolagem.contentY,
            chave: chave
        }
    }

    function restaurarRetrato(est) {
        if (!est || typeof est !== "object")
            return
        if (typeof est.chave === "string" && est.chave !== "")
            chave = est.chave
        const f = est.ficha && typeof est.ficha === "object" ? est.ficha : est
        if (typeof est.papel === "string" && est.papel !== "")
            papel = est.papel
        const idOriginal = ficha ? ficha.id : (f.id || "")
        const atualizadoOriginal = ficha ? (ficha.atualizadoEm || "") : ""
        const mesclada = Object.assign({}, ficha || {}, f, {
            id: idOriginal,
            atualizadoEm: atualizadoOriginal,
            veiculos: Array.isArray(f.veiculos) ? f.veiculos : (ficha && Array.isArray(ficha.veiculos) ? ficha.veiculos : [])
        })
        preencher(mesclada, true)
        if (typeof est.rolagemY === "number")
            Qt.callLater(() => { rolagem.contentY = Math.max(0, Math.min(est.rolagemY, Math.max(0, rolagem.contentHeight - rolagem.height))) })
        alterado = comparacao.mudou(dadosDaFicha())
    }

    // T081 F2: `anotar` vem do "Anotar" da janelinha de descartar; devolve true quando o núcleo guardou.
    function guardarRascunhoAgora(anotar) {
        timerRascunho.stop()
        conferirAlteracao()
        if (!alterado || carregando || trabalhoDesativadoId !== "")
            return false
        const tituloPessoa = nome.texto.trim() !== "" ? nome.texto.trim()
                           : (ficha && ficha.nome ? ficha.nome : (papel === "fornecedor" ? "Novo fornecedor" : "Novo cliente"))
        const r = Api.chamar("trabalho_guardar", {
            id: rascunhoId,
            tipo: "pessoa",
            alvoId: ficha && ficha.id ? ficha.id : "",
            titulo: tituloPessoa,
            estado: coletarRetrato(),
            baseAtualizadoEm: ficha && ficha.atualizadoEm ? ficha.atualizadoEm : "",
            chaveOperacao: chave,
            anotar: anotar === true
        })
        if (r.ok && r.dados) {
            rascunhoId = r.dados.id || rascunhoId
            rascunhoStatus = "Guardado às " + (r.dados.guardadoHora || "")
            rascunhoFalhou = false
            return true
        }
        rascunhoStatus = "Não foi possível guardar"
        rascunhoFalhou = true
        return false
    }

    function concluirRascunho() {
        timerRascunho.stop()
        if (trabalhoDesativadoId !== "") {
            janela.chamarGerente("trabalho_gerente_concluir", {
                id: trabalhoDesativadoId,
                motivo: "Cadastro salvo pelo gerente"
            }, () => {})
            trabalhoDesativadoId = ""
        } else if (rascunhoId !== "" || alterado) {
            Api.chamar("trabalho_concluir", {
                id: rascunhoId,
                tipo: "pessoa",
                alvoId: ficha && ficha.id ? ficha.id : ""
            })
        }
        rascunhoId = ""
        rascunhoStatus = ""
        rascunhoFalhou = false
    }

    function descartarRascunho(depois) {
        timerRascunho.stop()
        if (trabalhoDesativadoId !== "") {
            const desc = nome.texto.trim() || (ficha && ficha.nome ? ficha.nome : "Cadastro")
            janela.descartarTrabalhoDesativado(trabalhoDesativadoId, desc, () => {
                trabalhoDesativadoId = ""
                rascunhoId = ""
                rascunhoStatus = ""
                rascunhoFalhou = false
                if (depois)
                    depois()
            })
            return
        }
        if (rascunhoId !== "") {
            Api.chamar("trabalho_descartar", { id: rascunhoId, motivo: "Descartado no cadastro de pessoa" })
        } else if (alterado) {
            Api.chamar("trabalho_concluir", {
                id: "",
                tipo: "pessoa",
                alvoId: ficha && ficha.id ? ficha.id : ""
            })
        }
        rascunhoId = ""
        rascunhoStatus = ""
        rascunhoFalhou = false
        if (depois)
            depois()
    }

    Timer {
        id: timerRascunho
        interval: 600
        onTriggered: tela.guardarRascunhoAgora()
    }

    function preencher(f, retomando) {
        const emCarga = carregando
        carregando = true
        ficha = f
        codigo.texto = f.codigo
        cliente.checked = f.cliente
        fornecedor.checked = f.fornecedor
        tipoJ.checked = f.tipo === "J"
        tipoF.checked = f.tipo !== "J"
        documento.texto = f.documento
        nome.texto = f.nome
        fantasia.texto = f.fantasia
        ie.texto = f.ie
        isento.checked = f.indicadorIe === 2
        telefone.texto = f.telefone
        celular.texto = f.celular
        email.texto = f.email
        cep.texto = f.cep
        logradouro.texto = f.logradouro
        numero.texto = f.numero
        complemento.texto = f.complemento
        bairro.texto = f.bairro
        municipio.texto = f.municipio
        uf.indice = Math.max(0, ufs.indexOf(f.uf))
        limite.texto = f.limiteCredito
        diaVencimento.texto = f.diaVencimento
        observacoes.texto = f.observacoes
        ativo.checked = f.ativo
        veiculos.clear()
        for (const v of f.veiculos)
            veiculos.append({ placa: v.placa, descricao: v.descricao })
        for (const c of todosCampos())
            c.erro = ""
        if (!retomando) {
            fichaBase = coletar()
            comparacao.fixar(dadosDaFicha())
            alterado = false
        }
        carregando = emCarga
    }

    function dadosDaFicha() {
        return coletar()
    }

    function conferirAlteracao() {
        if (!carregando)
            comparacao.conferir(dadosDaFicha(), "pessoa", ficha ? ficha.id : "", trabalhoDesativadoId)
    }

    function todosCampos() {
        return [codigo, documento, nome, fantasia, ie, telefone, celular, email, cep, logradouro, numero,
                complemento, bairro, municipio, limite, diaVencimento, observacoes, uf]
    }

    function coletar() {
        const lista = []
        for (let i = 0; i < veiculos.count; i++) {
            const v = veiculos.get(i)
            lista.push({ placa: v.placa, descricao: v.descricao })
        }
        return {
            id: ficha ? ficha.id : "",
            codigo: codigo.texto,
            cliente: cliente.checked,
            fornecedor: fornecedor.checked,
            tipo: tipoJ.checked ? "J" : "F",
            nome: nome.texto,
            fantasia: tipoJ.checked ? fantasia.texto : "",
            documento: documento.texto,
            ie: tipoJ.checked ? ie.texto : "",
            indicadorIe: tipoJ.checked && isento.checked ? 2 : 9,
            telefone: telefone.texto,
            celular: celular.texto,
            email: email.texto,
            cep: cep.texto,
            logradouro: logradouro.texto,
            numero: numero.texto,
            complemento: complemento.texto,
            bairro: bairro.texto,
            municipio: municipio.texto,
            municipioIbge: ficha ? ficha.municipioIbge : "",
            uf: uf.indice > 0 ? ufs[uf.indice] : "",
            limiteCredito: limite.texto,
            diaVencimento: diaVencimento.texto,
            observacoes: observacoes.texto,
            ativo: ativo.checked,
            veiculos: lista
        }
    }

    function rolarAte(item, aoTerminar) {
        if (!item)
            return
        if (janela && typeof janela.rolarAteItem === "function") {
            janela.rolarAteItem(rolagem, item, 120, aoTerminar)
            return
        }
        const y = item.mapToItem(rolagem.contentItem, 0, 0).y
        if (y < rolagem.contentY + 20 || y + item.height > rolagem.contentY + rolagem.height - 20)
            rolagem.contentY = Math.max(0, Math.min(y - 120, rolagem.contentHeight - rolagem.height))
        if (typeof aoTerminar === "function")
            aoTerminar(false)
    }

    // NCG-1 / NCG-2: validação progressiva alinhada às regras de `pessoas::validar`.
    function pendenciasDeValidacao() {
        const lista = []
        const docLimpo = documento.texto.replace(/[^0-9A-Za-z]/g, "").toUpperCase()
        if (docLimpo !== "") {
            const docOk = docLimpo.length === 11 ? documento.cpfValido(docLimpo)
                        : docLimpo.length === 14 ? documento.cnpjValido(docLimpo) : false
            if (!docOk) {
                const ehCnpj = juridica || docLimpo.length > 11
                lista.push({
                    chave: "documento",
                    item: documento,
                    rolagem: rolagem,
                    titulo: ehCnpj ? "CNPJ inválido" : "CPF inválido",
                    texto: ehCnpj ? "CNPJ inválido. Confira os números e as letras." : "CPF inválido. Confira os números."
                })
            } else {
                documento.erro = ""
            }
        } else {
            documento.erro = ""
        }
        if (nome.texto.trim() === "") {
            lista.push({
                chave: "nome",
                item: nome,
                rolagem: rolagem,
                titulo: juridica ? "Falta a razão social" : "Falta o nome",
                texto: juridica ? "Digite a razão social." : "Digite o nome."
            })
        } else {
            nome.erro = ""
        }
        const em = email.texto.trim().toLowerCase()
        if (em !== "") {
            const partes = em.split("@")
            const emailOk = partes.length === 2 && partes[0] !== "" && partes[1].indexOf(".") >= 0
                            && em.indexOf(" ") < 0 && em.length <= 80
            if (!emailOk) {
                lista.push({
                    chave: "email",
                    item: email,
                    rolagem: rolagem,
                    titulo: "E-mail inválido",
                    texto: "E-mail inválido (ex.: nome@empresa.com.br)."
                })
            } else {
                email.erro = ""
            }
        } else {
            email.erro = ""
        }
        const digCep = cep.texto.replace(/\D/g, "")
        if (digCep !== "" && digCep.length !== 8) {
            lista.push({
                chave: "cep",
                item: cep,
                rolagem: rolagem,
                titulo: "CEP incompleto",
                texto: "O CEP tem 8 números (ex.: 18320-095)."
            })
        } else {
            cep.erro = ""
        }
        const diaTxt = diaVencimento.texto.trim()
        if (diaTxt !== "") {
            const diaNum = Number(diaTxt)
            if (!/^\d+$/.test(diaTxt) || diaNum < 1 || diaNum > 31) {
                lista.push({
                    chave: "diaVencimento",
                    item: diaVencimento,
                    rolagem: rolagem,
                    titulo: "Dia de vencimento inválido",
                    texto: "Use um dia de 1 a 31 (ou deixe vazio)."
                })
            } else {
                diaVencimento.erro = ""
            }
        } else {
            diaVencimento.erro = ""
        }
        return lista
    }

    function salvar() {
        for (const c of todosCampos())
            c.erro = ""
        if (janela.iniciarValidacaoProgressiva(tela, tela.pendenciasDeValidacao))
            return
        const eraNova = nova
        // R24 (DP-23, decisão do proprietário de 25/11/2026): mudar o limite
        // de crédito pede a senha do gerente, para esta gravação.
        const pedido = coletar()
        pedido.trabalhoId = trabalhoDesativadoId || rascunhoId
        janela.chamarGerente("pessoa_salvar", pedido, r => {
            if (r.ok) {
                janela.encerrarValidacaoProgressiva(tela)
                concluirRascunho()
                chave = Api.novaChave()
                preencher(r.dados)
                pessoaId = r.dados.id
                janela.avisar(eraNova ? "Cadastro feito." : "Alterações salvas.", "ok")
                if (tela.voltarAoConcluir) {
                    // T081 F3: veio dos Rascunhos; concluída a ficha, volta para lá.
                    tela.voltarAoConcluir = false
                    janela.voltar()
                }
            } else {
                mostrarErro(r.campo, r.erro)
            }
        }, chave)
    }

    function mostrarErro(campo, mensagem) {
        const campos = {
            codigo: codigo, documento: documento, nome: nome, fantasia: fantasia, ie: ie, telefone: telefone,
            celular: celular, email: email, cep: cep, logradouro: logradouro, numero: numero,
            complemento: complemento, bairro: bairro, municipio: municipio, uf: uf, limiteCredito: limite, diaVencimento: diaVencimento,
            observacoes: observacoes,
            // A recusa por falta do gerente: aqui, só o limite de crédito é dele (R24).
            gerente: limite
        }
        let alvo = campo ? campos[campo] : null
        const v = campo ? campo.match(/^veiculos\.(\d+)\.(\w+)$/) : null
        if (v) {
            const linha = repVeiculos.itemAt(parseInt(v[1]))
            if (linha)
                alvo = linha.campo(v[2])
        }
        if (alvo) {
            alvo.erro = mensagem
            rolarAte(alvo, () => {
                if (typeof alvo.focar === "function")
                    alvo.focar()
            })
        }
        janela.avisar(mensagem, "erro")
    }

    function marcarAlterado() {
        if (!carregando) {
            conferirAlteracao()
            if (alterado)
                timerRascunho.restart()
            else
                timerRascunho.stop()
            if (janela)
                janela.reavaliarValidacaoProgressiva(tela)
        }
    }

    function aoEsc() {
        conferirAlteracao()
        if (trabalhoDesativadoId !== "") {
            const desc = nome.texto.trim() || (ficha && ficha.nome ? ficha.nome : "Cadastro")
            janela.confirmarSaidaTrabalhoDesativado(desc, () => janela.voltar())
        } else if (alterado)
            janela.confirmarDescarteOuAnotar("Descartar alterações?",
                                             "O que você mudou neste cadastro ainda não foi salvo. Anotar guarda nos Rascunhos para terminar depois.",
                                             () => tela.descartarRascunho(() => janela.voltar()),
                                             () => tela.guardarRascunhoAgora(true))
        else
            janela.voltar()
    }

    function dataHora(iso) {
        return iso ? Qt.formatDateTime(new Date(iso), "dd/MM/yyyy 'às' HH:mm") : ""
    }

    function adicionarVeiculo() {
        veiculos.append({ placa: "", descricao: "" })
        marcarAlterado()
        Qt.callLater(() => {
            const linha = repVeiculos.itemAt(veiculos.count - 1)
            if (linha)
                linha.focar()
        })
    }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active
        onActivated: tela.salvar()
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.margem
        anchors.topMargin: Tema.margem - 12
        anchors.bottomMargin: 0
        spacing: 12

        Cabecalho {
            sensivel: true
            titulo: tela.nova ? (tela.papel === "fornecedor" ? "Novo fornecedor" : "Novo cliente") : tela.ficha.nome
            subtitulo: {
                if (!tela.ficha)
                    return ""
                if (tela.nova)
                    return "Só o nome é obrigatório. Para emitir nota, preencha CPF/CNPJ e endereço."
                let s = "Código " + (tela.ficha.codigo || "a definir") + (tela.ficha.codigoPendente ? " (aguardando confirmação)" : "")
                if (tela.ficha.compras > 0)
                    s += " · " + tela.ficha.compras + (tela.ficha.compras === 1 ? " compra lançada" : " compras lançadas")
                if (tela.ficha.atualizadoEm)
                    s += " · alterado" + (tela.ficha.atualizadoPor ? " por " + tela.ficha.atualizadoPor : "")
                         + " em " + tela.dataHora(tela.ficha.atualizadoEm)
                return s
            }
            Layout.fillWidth: true
            Rotulo {
                readonly property bool estadoDoTopo: true
                visible: tela.alterado && tela.rascunhoStatus !== ""
                text: tela.rascunhoStatus
                color: tela.rascunhoFalhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: 6
            }
            Rotulo {
                readonly property bool estadoDoTopo: true
                visible: tela.alterado
                text: "Não salvo"
                color: Tema.vermelhoNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: 6
            }
            Botao {
                text: "Salvar"
                icone: "check"
                atalho: "F2"
                onClicked: tela.salvar()
            }
        }

        Flickable {
            ArrastoLista {}
            id: rolagem
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            contentWidth: width
            contentHeight: corpo.implicitHeight + Tema.margem + 8
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}

            Linha {
                id: corpo
                width: rolagem.width - 14
                y: 6
                spacing: 18

                ColumnLayout {
                    spacing: 14
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignTop

                    Faixa {
                        titulo: "Identificação"
                        Layout.fillWidth: true

                        Linha {
                            colunasEstreito: 2
                            spacing: 22
                            Layout.fillWidth: true
                            ButtonGroup { id: grupoTipo }
                            Marcar {
                                id: tipoF
                                text: "Pessoa física"
                                ButtonGroup.group: grupoTipo
                                onToggled: tela.marcarAlterado()
                            }
                            Marcar {
                                id: tipoJ
                                text: "Empresa (CNPJ)"
                                ButtonGroup.group: grupoTipo
                                onToggled: tela.marcarAlterado()
                            }
                            Item { Layout.fillWidth: true }
                            Marcar {
                                id: cliente
                                text: "Cliente"
                                onToggled: tela.marcarAlterado()
                            }
                            Marcar {
                                id: fornecedor
                                text: "Fornecedor"
                                onToggled: tela.marcarAlterado()
                            }
                        }
                        Linha {
                            spacing: 12
                            Layout.fillWidth: true
                            Campo {
                                id: documento
                                sensivel: true
                                // Verde quando o documento está completo e certo (0.9.18).
                                conferir: tela.juridica ? "cnpj" : "cpf"
                                rotulo: tela.juridica ? "CNPJ" : "CPF"
                                dica: tela.juridica ? "00.000.000/0000-00" : "000.000.000-00"
                                maximo: 20
                                maiusculas: true
                                Layout.preferredWidth: 270
                                onEditado: {
                                    const limpo = texto.replace(/[^0-9A-Z]/g, "")
                                    if (limpo.length === 14)
                                        tipoJ.checked = true
                                    else if (limpo.length === 11 && /^[0-9]+$/.test(limpo))
                                        tipoF.checked = true
                                    tela.marcarAlterado()
                                }
                            }
                            Campo {
                                id: nome
                                corretor: "pessoa_salvar"
                                valorEnviado: d => d.nome
                                rotulo: tela.juridica ? "Razão social" : "Nome"
                                maximo: 100
                                tamanhoFonte: 18
                                altura: 40
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: codigo
                                rotulo: "Código"
                                // Vazio: o Rustinho dá o código ao salvar, da faixa deste caixa.
                                dica: !tela.ficha ? "" : tela.nova
                                      ? (tela.ficha.codigoPrevisto ? "Automático: " + tela.ficha.codigoPrevisto : "Automático")
                                      : "A definir"
                                maximo: 20
                                Layout.preferredWidth: 150
                                onEditado: tela.marcarAlterado()
                            }
                        }
                        // Código a definir, caixa bloqueado ou código que também é de outra pessoa.
                        Text {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            visible: !!tela.ficha && !!tela.ficha.codigoAviso
                            text: tela.ficha ? tela.ficha.codigoAviso : ""
                            textFormat: Text.PlainText
                            color: tela.ficha && tela.ficha.codigo && tela.ficha.codigoAviso ? Tema.vermelho : Tema.tintaSuave
                            font.family: Tema.texto
                            font.pixelSize: 13
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                        Linha {
                            visible: tela.juridica
                            spacing: 12
                            Layout.fillWidth: true
                            Campo {
                                id: fantasia
                                corretor: "pessoa_salvar"
                                valorEnviado: d => d.fantasia
                                rotulo: "Nome fantasia"
                                maximo: 60
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: ie
                                rotulo: "Inscrição estadual"
                                maximo: 20
                                maiusculas: true
                                Layout.preferredWidth: 200
                                onEditado: {
                                    if (texto !== "")
                                        isento.checked = false
                                    tela.marcarAlterado()
                                }
                            }
                            Marcar {
                                id: isento
                                text: "Isento de IE"
                                Layout.alignment: Qt.AlignBottom
                                Layout.bottomMargin: 6
                                onToggled: {
                                    if (checked)
                                        ie.texto = ""
                                    tela.marcarAlterado()
                                }
                            }
                        }
                        Marcar {
                            id: ativo
                            visible: !tela.nova
                            text: "Ativo (aparece na busca)"
                            onToggled: tela.marcarAlterado()
                        }
                    }

                    Faixa {
                        titulo: "Endereço"
                        Layout.fillWidth: true

                        Linha {
                            spacing: 12
                            Layout.fillWidth: true
                            Campo {
                                id: cep
                                rotulo: "CEP"
                                maximo: 9
                                Layout.preferredWidth: 130
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: logradouro
                                corretor: "pessoa_salvar"
                                valorEnviado: d => d.logradouro
                                rotulo: "Rua"
                                maximo: 80
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: numero
                                rotulo: "Número"
                                maximo: 20
                                Layout.preferredWidth: 100
                                onEditado: tela.marcarAlterado()
                            }
                        }
                        Linha {
                            spacing: 12
                            Layout.fillWidth: true
                            Campo {
                                id: complemento
                                corretor: "pessoa_salvar"
                                valorEnviado: d => d.complemento
                                rotulo: "Complemento"
                                maximo: 60
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: bairro
                                corretor: "pessoa_salvar"
                                valorEnviado: d => d.bairro
                                rotulo: "Bairro"
                                maximo: 60
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                        }
                        Linha {
                            spacing: 12
                            Layout.fillWidth: true
                            Campo {
                                id: municipio
                                corretor: "pessoa_salvar"
                                valorEnviado: d => d.municipio
                                rotulo: "Cidade"
                                maximo: 60
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                            Selecao {
                                id: uf
                                rotulo: "UF"
                                modelo: tela.ufs
                                Layout.preferredWidth: 100
                                onEscolhido: tela.marcarAlterado()
                            }
                        }
                    }

                    Faixa {
                        visible: cliente.checked
                        titulo: "Carros"
                        subtitulo: "a busca acha o cliente pela placa"
                        Layout.fillWidth: true

                        Repeater {
                            id: repVeiculos
                            model: veiculos
                            delegate: LinhaVeiculo {
                                Layout.fillWidth: true
                                onMudou: (campo, valor) => {
                                    veiculos.setProperty(index, campo, valor)
                                    tela.marcarAlterado()
                                }
                                onRemover: {
                                    veiculos.remove(index)
                                    tela.marcarAlterado()
                                }
                            }
                        }
                        Botao {
                            text: "Adicionar carro"
                            icone: "mais"
                            tipo: "secundario"
                            onClicked: tela.adicionarVeiculo()
                        }
                    }
                }

                ColumnLayout {
                    spacing: 14
                    Layout.preferredWidth: Math.min(420, Math.max(340, corpo.width * 0.33))
                    Layout.maximumWidth: 420
                    Layout.alignment: Qt.AlignTop

                    Faixa {
                        titulo: "Contato"
                        corTitulo: Tema.verdeEscuro
                        Layout.fillWidth: true

                        Linha {
                            spacing: 12
                            Layout.fillWidth: true
                            Campo {
                                id: celular
                                rotulo: "Celular / WhatsApp"
                                maximo: 20
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: telefone
                                rotulo: "Telefone"
                                maximo: 20
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                        }
                        Campo {
                            id: email
                            rotulo: "E-mail"
                            maximo: 80
                            Layout.fillWidth: true
                            onEditado: tela.marcarAlterado()
                        }
                    }

                    Faixa {
                        visible: cliente.checked
                        titulo: "Crediário"
                        Layout.fillWidth: true
                        Linha {
                            spacing: 12
                            Layout.fillWidth: true
                            Campo {
                                id: limite
                                rotulo: "Limite de crédito"
                                prefixo: "R$"
                                numerico: true
                                maximo: 16
                                dica: "Sem limite"
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: diaVencimento
                                rotulo: "Dia do convênio"
                                numerico: true
                                maximo: 2
                                dica: "1 a 31"
                                Layout.preferredWidth: 150
                                onEditado: tela.marcarAlterado()
                            }
                        }
                        Nota {
                            text: "Passar do limite só gera aviso na venda. Com o dia do convênio, as parcelas vencem sempre nesse dia; sem ele, a cada 30 dias."
                            font.pixelSize: 14
                            Layout.fillWidth: true
                        }
                        Botao {
                            visible: !tela.nova
                            text: "Ver o que deve"
                            tipo: "secundario"
                            onClicked: tela.janela.abrir("TelaReceber", { clienteInicial: tela.pessoaId })
                        }
                    }

                    Faixa {
                        titulo: "Observações"
                        Layout.fillWidth: true
                        AreaTexto {
                            id: observacoes
                            corretor: "pessoa_salvar"
                            valorEnviado: d => d.observacoes
                            dica: tela.papel === "fornecedor" ? "Ex.: vendedor João, entrega às terças" : "Ex.: mecânico, prefere peça original"
                            Layout.fillWidth: true
                            onEditado: tela.marcarAlterado()
                        }
                    }

                    Faixa {
                        visible: !tela.nova && tela.ficha && tela.ficha.historico.length > 0
                        titulo: "Histórico"
                        espacamento: 10
                        Layout.fillWidth: true
                        Repeater {
                            model: tela.ficha ? tela.ficha.historico : []
                            delegate: Rectangle {
                                id: faixaDaLista
                                required property var modelData
                                Layout.fillWidth: true
                                required property int index
                                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                                readonly property bool par: (index + 1) % 2 === 0
                                color: Tema.faixa(faixaDaLista.par)
                                palette.window: Tema.superficie(color)
                                radius: Tema.raioCampo
                                implicitHeight: conteudoDaFaixa.implicitHeight + 8
                                implicitWidth: conteudoDaFaixa.implicitWidth + 16
                                ColumnLayout {
                                    id: conteudoDaFaixa
                                    x: 8
                                    y: 4
                                    width: faixaDaLista.width - 16
                                    spacing: 1
                                    Text {
                                        text: tela.dataHora(modelData.quando) + " · " + (modelData.usuario || "alguém") + " " + modelData.descricao
                                        textFormat: Text.PlainText
                                        color: Tema.tintaDaFaixa(faixaDaLista.par)
                                        font.family: Tema.texto
                                        font.weight: Font.DemiBold
                                        font.pixelSize: 14
                                        wrapMode: Text.WordWrap
                                        Layout.fillWidth: true
                                    }
                                    Repeater {
                                        model: modelData.detalhes
                                        delegate: Nota {
                                            required property string modelData
                                            text: modelData
                                            font.pixelSize: 14
                                            Layout.fillWidth: true
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Component.onCompleted: carregar()
    StackView.onActivated: {
        if (janela && janela.retornandoDeF11)
            return
        if (guiarAoAbrir) {
            // T081 F3: rascunho retomado: a guia acende no que falta; sem pendência, cursor no fim do documento.
            guiarAoAbrir = false
            Qt.callLater(() => {
                if (!janela.iniciarValidacaoProgressiva(tela, tela.pendenciasDeValidacao))
                    documento.focarNoFim()
            })
            return
        }
        if (nova)
            documento.focar()
        else
            rolagem.forceActiveFocus()
    }
}
