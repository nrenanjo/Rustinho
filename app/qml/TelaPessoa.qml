import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Cadastro de cliente ou fornecedor: duas partes do mesmo rascunho.
FocusScope {
    id: tela
    property string pessoaId: ""
    property string buscaInicial: ""
    property bool veioDaLista: false
    readonly property real folga: Tema.medio || Tema.estreito ? Tema.e4 : Tema.e6
    property bool segundaParte: false
    property int carroEmEdicao: -1
    property real posicaoCadastro: 0
    property real posicaoHistorico: 0
    property var credito: null
    property var historicoCompleto: null
    property bool oferecerNovo: false
    property string cadastroRepetido: ""
    Timer { id: guardaDoNovo; interval: 1000 }

    function mudarParte(segunda) {
        if (segundaParte === segunda)
            return
        if (segunda)
            posicaoCadastro = rolagem.contentY
        else
            posicaoHistorico = rolagem.contentY
        segundaParte = segunda
        rolagem.forceActiveFocus()
        rolagem.contentY = segunda ? posicaoHistorico : posicaoCadastro
        if (segunda && pessoaId)
            lerHistorico()
        if (alterado)
            guardarRascunhoAgora()
    }

    function lerHistorico() {
        const h = Api.chamar("pessoa_abrir", { id: pessoaId, historicoCompleto: true })
        historicoCompleto = h.ok ? h.dados.historico : null
        if (!h.ok)
            ServicosDaTela.avisar(h.erro, "erro")
        if (cliente.checked) {
            const r = Api.chamar("receber_cliente", { id: pessoaId, todas: false })
            credito = r.ok ? r.dados.situacao : null
            if (!r.ok)
                ServicosDaTela.avisar(r.erro, "erro")
        }
    }

    function editarCarro(indice) {
        carroEmEdicao = indice
        Qt.callLater(() => {
            const linha = repVeiculos.itemAt(indice)
            if (linha && carroEmEdicao === indice)
                linha.focar()
        })
    }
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
    AvisoDaEdicao { id: avisoDaEdicao; trabalho: registro; temSalvar: true; alterado: tela.alterado }
    property bool carregando: true
    // R2 (REC-1 / REC-2): retrato único do cadastro de pessoa e indicador honesto de rascunho guardado.
    property var rascunhoRecuperado: null
    // T081 F5: a ficha (no formato do `coletar()`) como estava quando o rascunho começou; vai junto no retrato.
    property var fichaBase: null
    // T081 F3: rascunho retomado → a guia acende no que falta; vindo dos Rascunhos → salvar volta para lá.
    property bool guiarAoAbrir: false
    property bool voltarAoConcluir: false
    property alias trabalhoDesativadoId: registro.trabalhoDesativadoId
    property alias rascunhoId: registro.rascunhoId
    property alias rascunhoStatus: registro.rascunhoStatus
    property alias rascunhoFalhou: registro.rascunhoFalhou
    readonly property bool nova: !ficha || ficha.id === ""
    property bool juridica: false

    ListModel { id: veiculos }

    function carregar() {
        chave = Api.novaChave()
        carregando = true
        const c = Api.chamar("ufs_listar")
        if (c.ok)
            ufs = [""].concat(c.dados.ufs)
        else
            ServicosDaTela.avisar("Não consegui listar os estados. Reabra a ficha para trocar o estado.", "erro")
        const r = pessoaId ? Api.chamar("pessoa_abrir", { id: pessoaId }) : Api.chamar("pessoa_nova", { papel: papel })
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            ServicosDaTela.voltar()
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
                    ? ServicosDaTela.mesclarRascunho(est.base, anotada, fichaBase) : null
            if (m && m.conflitos.length > 0) {
                carregando = false
                ServicosDaTela.escolherDoRascunho(m.conflitos.map(c => ({
                    chave: c.chave, rotulo: rotuloDoCampo(c.chave),
                    agora: textoDoCampo(c.chave, c.agora), anotado: textoDoCampo(c.chave, c.anotado)
                })), escolhas => {
                    for (const c of m.conflitos)
                        m.ficha[c.chave] = escolhas[c.chave] === "agora" ? c.agora : c.anotado
                    restaurarRetrato(Object.assign({}, est, { ficha: m.ficha }))
                    rascunhoStatus = alterado ? status : ""
                    Qt.callLater(() => {
                        if (!ServicosDaTela.iniciarValidacaoProgressiva(tela, tela.pendenciasDeValidacao))
                            documento.focarNoFim()
                    })
                }, () => ServicosDaTela.voltar())
                return
            }
            restaurarRetrato(m ? Object.assign({}, est, { ficha: m.ficha }) : est)
            guiarAoAbrir = true
            rascunhoStatus = alterado ? status : ""
        }
        carregando = false
        if (nova && buscaInicial && !guiarAoAbrir) {
            if (/^[0-9./ -]+$/.test(buscaInicial) && buscaInicial.length <= documento.maximo) {
                documento.texto = buscaInicial
                documento.editado()
            } else {
                nome.texto = buscaInicial
                marcarAlterado()
            }
            buscaInicial = ""
        }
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
            segundaParte: segundaParte,
            carroEmEdicao: carroEmEdicao,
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
        carroEmEdicao = Number.isInteger(est.carroEmEdicao) && est.carroEmEdicao < veiculos.count ? est.carroEmEdicao : -1
        mudarParte(est.segundaParte === true)
        if (typeof est.rolagemY === "number")
            Qt.callLater(() => { rolagem.contentY = Math.max(0, Math.min(est.rolagemY, Math.max(0, rolagem.contentHeight - rolagem.height))) })
        alterado = comparacao.mudou(dadosDaFicha())
    }

    RascunhoDaTela.Registro {
        id: registro
        retrato: () => tela.coletarRetrato()
        tipo: "pessoa"
        alvoId: tela.ficha && tela.ficha.id ? tela.ficha.id : ""
    }

    // T081 F2: `anotar` vem do "Anotar" da janelinha de descartar; devolve true quando o núcleo guardou.
    function guardarRascunhoAgora(anotar) {
        timerRascunho.stop()
        conferirAlteracao()
        if (!alterado || carregando || trabalhoDesativadoId !== "")
            return false
        const tituloPessoa = nome.texto.trim() !== "" ? nome.texto.trim()
                           : (ficha && ficha.nome ? ficha.nome : (papel === "fornecedor" ? "Novo fornecedor" : "Novo cliente"))
        const r = registro.guardar({
            titulo: tituloPessoa,
            baseAtualizadoEm: ficha && ficha.atualizadoEm ? ficha.atualizadoEm : "",
            chaveOperacao: chave,
            anotar: anotar === true
        })
        return r.ok && !!r.dados
    }

    function concluirRascunho() {
        timerRascunho.stop()
        registro.concluir("Cadastro salvo pelo gerente", alterado)
    }

    function descartarRascunho(depois) {
        timerRascunho.stop()
        const desc = nome.texto.trim() || (ficha && ficha.nome ? ficha.nome : "Cadastro")
        registro.descartar("Descartado no cadastro de pessoa", desc, alterado, depois)
    }

    RascunhoDaTela.Relogio {
        id: timerRascunho
        onVez: tela.guardarRascunhoAgora()
    }

    function preencher(f, retomando) {
        const emCarga = carregando
        carregando = true
        ficha = f
        codigo.texto = f.codigo
        cliente.checked = f.cliente
        fornecedor.checked = f.fornecedor
        juridica = f.tipo === "J"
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
        if (f.uf && !ufs.includes(f.uf))
            ufs = (ufs.length ? ufs : [""]).concat([f.uf])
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
            comparacao.conferir(dadosDaFicha(), "pessoa", ficha ? ficha.id : "", trabalhoDesativadoId, registro)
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
            tipo: juridica ? "J" : "F",
            nome: nome.texto,
            fantasia: juridica ? fantasia.texto : "",
            documento: documento.texto,
            ie: juridica ? ie.texto : "",
            indicadorIe: juridica && isento.checked ? 2 : 9,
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

    // Onde a luz vai quando não falta mais nada: quem salva é a pessoa.
    readonly property Item botaoDeSalvar: salvarNoAlto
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
        for (const p of lista)
            p.preparar = () => tela.mudarParte(p.item === diaVencimento)
        return lista
    }

    function salvar() {
        if (oferecerNovo)
            return
        for (const c of todosCampos())
            c.erro = ""
        if (ServicosDaTela.iniciarValidacaoProgressiva(tela, tela.pendenciasDeValidacao))
            return
        const eraNova = nova
        // R24 (DP-23, decisão do proprietário de 25/11/2026): mudar o limite
        // de crédito pede a senha do gerente, para esta gravação.
        const pedido = coletar()
        pedido.trabalhoId = trabalhoDesativadoId || rascunhoId
        ServicosDaTela.chamarGerente("pessoa_salvar", pedido, r => {
            if (r.ok) {
                ServicosDaTela.encerrarValidacaoProgressiva(tela)
                concluirRascunho()
                chave = Api.novaChave()
                preencher(r.dados)
                pessoaId = r.dados.id
                carroEmEdicao = -1
                if (segundaParte)
                    lerHistorico()
                if (eraNova && veioDaLista && !voltarAoConcluir) {
                    oferecerNovo = true
                    guardaDoNovo.restart()
                }
                ServicosDaTela.avisar(eraNova ? "Cadastro feito." : "Alterações salvas.", "ok")
                if (tela.voltarAoConcluir) {
                    // T081 F3: veio dos Rascunhos; concluída a ficha, volta para lá.
                    tela.voltarAoConcluir = false
                    ServicosDaTela.voltar()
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
        mudarParte(!!v || alvo === limite || alvo === diaVencimento || alvo === observacoes)
        if (v) {
            carroEmEdicao = parseInt(v[1])
            const linha = repVeiculos.itemAt(parseInt(v[1]))
            if (linha)
                alvo = linha.campo(v[2])
        }
        if (campo === "documento" && mensagem.includes("já está cadastrado")) {
            // Nunca abrir um homônimo por aproximação, nem escolher entre duplicatas de caixas diferentes.
            const r = Api.chamar("pessoas_buscar", { texto: documento.texto, inativos: true, completa: true })
            const limpo = t => (t || "").replace(/[^0-9A-Za-z]/g, "").toUpperCase()
            const iguais = r.ok ? r.dados.itens.filter(p => p.id !== pessoaId && limpo(p.documento) === limpo(documento.texto)) : []
            cadastroRepetido = iguais.length === 1 ? iguais[0].id : ""
        }
        if (alvo) {
            alvo.erro = mensagem
            ServicosDaTela.rolarAteCampo(rolagem, alvo, () => {
                if (typeof alvo.focar === "function")
                    alvo.focar()
            })
        }
        // O recado de um campo fica embaixo dele. Ao abismo vai só o que nenhum campo à vista mostra.
        if (!alvo || !alvo.visible)
            ServicosDaTela.avisar(mensagem, "erro")
    }

    function marcarAlterado() {
        if (!carregando) {
            oferecerNovo = false
            conferirAlteracao()
            if (alterado)
                timerRascunho.restart()
            else
                timerRascunho.stop()
            if (ServicosDaTela.disponivel)
                ServicosDaTela.reavaliarValidacaoProgressiva(tela)
        }
    }

    function aoEsc() {
        if (this.segundaParte) {
            mudarParte(false)
            return
        }
        conferirAlteracao()
        if (trabalhoDesativadoId !== "") {
            const desc = nome.texto.trim() || (ficha && ficha.nome ? ficha.nome : "Cadastro")
            ServicosDaTela.confirmarSaidaTrabalhoDesativado(desc, () => ServicosDaTela.voltar())
        } else if (alterado)
            ServicosDaTela.confirmarDescarteOuAnotar("Descartar alterações?",
                                             "O que você mudou neste cadastro ainda não foi salvo. Anotar guarda nos Rascunhos para terminar depois.",
                                             () => tela.descartarRascunho(() => ServicosDaTela.voltar()),
                                             () => tela.guardarRascunhoAgora(true))
        else
            ServicosDaTela.voltar()
    }

    function dataHora(iso) {
        return iso ? Qt.formatDateTime(new Date(iso), "dd/MM/yyyy 'às' HH:mm") : ""
    }

    function adicionarVeiculo() {
        veiculos.append({ placa: "", descricao: "" })
        editarCarro(veiculos.count - 1)
        marcarAlterado()
    }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active && !ServicosDaTela.temJanelinhaAberta
        onActivated: tela.salvar()
    }

    ColumnLayout {
        id: colunaDaTela
        anchors.fill: parent
        anchors.leftMargin: Math.max(Tema.medida.margem, (tela.width - Tema.medida.ficha) / 2)
        anchors.rightMargin: anchors.leftMargin
        anchors.topMargin: Tema.fino ? Tema.e3 : Tema.medida.topo
        anchors.bottomMargin: 0
        spacing: Tema.e2

        Cabecalho {
            // A ficha para no meio da janela larga; a seta e o título ficam no canto, como em todas as telas (D-V1).
            Layout.leftMargin: Tema.medida.margem - colunaDaTela.anchors.leftMargin
            Layout.rightMargin: Layout.leftMargin
            sensivel: true
            titulo: tela.nova ? (tela.papel === "fornecedor" ? "Novo fornecedor" : "Novo cliente") : tela.ficha.nome
            subtitulo: {
                if (!tela.ficha)
                    return ""
                if (tela.nova)
                    return "Só o nome é obrigatório. Para emitir nota, preencha CPF/CNPJ e endereço."
                if (tela.segundaParte)
                    return [(cliente.checked ? "Cliente " : "Fornecedor ") + tela.ficha.codigo,
                            [municipio.texto, tela.ufs[uf.indice]].filter(Boolean).join(", ")].filter(Boolean).join(" · ")
                return tela.juridica ? "Cadastro · Pessoa jurídica" : "Cadastro · Pessoa física"
            }
            Layout.fillWidth: true
            Rotulo {
                readonly property bool estadoDoTopo: true
                visible: tela.alterado && tela.rascunhoStatus !== "" && tela.rascunhoStatus !== avisoDaEdicao.dito
                text: tela.rascunhoStatus
                color: tela.rascunhoFalhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: Tema.e1
            }
            Rotulo {
                readonly property bool estadoDoTopo: true
                visible: tela.alterado && !avisoDaEdicao.noAbismo
                text: "Não salvo"
                color: Tema.vermelhoNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: Tema.e1
            }
            Botao {
                id: salvarNoAlto
                text: tela.oferecerNovo ? (tela.papel === "fornecedor" ? "Novo fornecedor" : "Novo cliente") : "Salvar"
                icone: tela.oferecerNovo ? "mais" : "check"
                atalho: tela.oferecerNovo ? "" : "F2"
                enabled: !tela.oferecerNovo || !guardaDoNovo.running
                onClicked: {
                    if (tela.oferecerNovo)
                        ServicosDaTela.substituir("TelaPessoa", { papel: tela.papel, veioDaLista: true })
                    else
                        tela.salvar()
                }
            }
        }

        Flickable {
            ArrastoLista {}
            id: rolagem
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            contentWidth: width
            contentHeight: corpo.implicitHeight + Tema.e6 * 2
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            SeguirFoco { rolagem: rolagem }

            GridLayout {
                id: corpo
                width: rolagem.width - Tema.e4
                x: Tema.e2
                y: Tema.e3
                columns: Tema.estreito ? 1 : 2
                columnSpacing: Tema.medida.entreCartoes
                rowSpacing: Tema.medida.entreCartoes
                uniformCellWidths: true

                ColumnLayout {
                    visible: !tela.segundaParte
                    spacing: Tema.e3
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Layout.alignment: Qt.AlignTop
                    Faixa {
                        titulo: "Identificação"
                        Layout.fillWidth: true
                        preenchimento: tela.folga
                        espacamento: Tema.e2
                        Pilulas {
                            objectName: "tipoDePessoa"
                            nome: "Tipo de pessoa"
                            modelo: [{id: "F", nome: "Pessoa física"}, {id: "J", nome: "Empresa (CNPJ)"}]
                            atual: tela.juridica ? "J" : "F"
                            onEscolhido: id => {
                                tela.juridica = id === "J"
                                tela.marcarAlterado()
                            }
                        }
                        RowLayout {
                            spacing: Tema.e3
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
                        Campo {
                            id: nome
                            participa: tela.visible
                            corretor: "pessoa_salvar"
                            valorEnviado: d => d.nome
                            rotulo: tela.juridica ? "Razão social" : "Nome"
                            maximo: 100
                            Layout.fillWidth: true
                            Layout.preferredWidth: 0
                            onEditado: tela.marcarAlterado()
                        }
                        Linha {
                            spacing: Tema.e3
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
                                Layout.fillWidth: true
                                Layout.preferredWidth: 0
                                onEditado: {
                                    tela.cadastroRepetido = ""
                                    const limpo = texto.replace(/[^0-9A-Z]/g, "")
                                    if (limpo.length === 14)
                                        tela.juridica = true
                                    else if (limpo.length === 11 && /^[0-9]+$/.test(limpo))
                                        tela.juridica = false
                                    tela.marcarAlterado()
                                }
                            }
                            Campo {
                                id: codigo
                                rotulo: "Código"
                                // Vazio: o Rustinho dá o código ao salvar, da faixa deste caixa.
                                dica: !tela.ficha ? "" : tela.nova
                                      ? (tela.ficha.codigoPrevisto ? "Automático: " + tela.ficha.codigoPrevisto : "Automático")
                                      : "A definir"
                                maximo: 20
                                Layout.fillWidth: true
                                Layout.preferredWidth: 0
                                onEditado: tela.marcarAlterado()
                            }
                        }
                        // Código a definir, caixa bloqueado ou código que também é de outra pessoa.
                        Text {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            visible: !!tela.ficha && !!tela.ficha.codigoAviso
                            text: tela.ficha?.codigoAviso || ""
                            textFormat: Text.PlainText
                            color: tela.ficha && tela.ficha.codigo && tela.ficha.codigoAviso ? Tema.vermelho : Tema.tintaSuave
                            font: Tema.letra.apoio
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                        LinkAcao {
                            visible: tela.cadastroRepetido !== "" && documento.erro !== ""
                            text: "Abrir esse cadastro"
                            onClicked: {
                                if (!tela.alterado || tela.guardarRascunhoAgora())
                                    ServicosDaTela.abrir("TelaPessoa", { pessoaId: tela.cadastroRepetido, papel: tela.papel })
                            }
                        }
                        Linha {
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            visible: tela.juridica
                            Campo {
                                id: fantasia
                                participa: tela.visible && tela.juridica
                                corretor: "pessoa_salvar"
                                valorEnviado: d => d.fantasia
                                rotulo: "Nome fantasia"
                                maximo: 60
                                Layout.fillWidth: true
                                Layout.preferredWidth: 0
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: ie
                                rotulo: "Inscrição estadual"
                                maximo: 20
                                maiusculas: true
                                Layout.fillWidth: true
                                Layout.preferredWidth: 0
                                onEditado: {
                                    if (texto !== "")
                                        isento.checked = false
                                    tela.marcarAlterado()
                                }
                            }
                        }
                        Marcar {
                            id: isento
                            text: "Isento de IE"
                            Layout.alignment: Qt.AlignBottom
                            visible: tela.juridica
                            onToggled: {
                                if (checked)
                                    ie.texto = ""
                                tela.marcarAlterado()
                            }
                        }
                        Marcar {
                            id: ativo
                            visible: !tela.nova
                            text: "Ativo (aparece na busca)"
                            onToggled: tela.marcarAlterado()
                        }
                    }
                }
                ColumnLayout {
                    visible: !tela.segundaParte
                    spacing: Tema.medida.entreCartoes
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Layout.alignment: Qt.AlignTop
                    Faixa {
                        titulo: "Endereço"
                        Layout.fillWidth: true
                        preenchimento: tela.folga
                        espacamento: Tema.e2

                        Linha {
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Campo {
                                id: cep
                                rotulo: "CEP"
                                maximo: 9
                                Layout.preferredWidth: Tema.medida.linhaDupla + Tema.medida.seta
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: logradouro
                                participa: tela.visible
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
                                Layout.preferredWidth: Tema.medida.linhaDupla + Tema.e6
                                onEditado: tela.marcarAlterado()
                            }
                        }
                        Linha {
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Campo {
                                id: complemento
                                participa: tela.visible
                                corretor: "pessoa_salvar"
                                valorEnviado: d => d.complemento
                                rotulo: "Complemento"
                                dica: "Opcional"
                                maximo: 60
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: bairro
                                participa: tela.visible
                                corretor: "pessoa_salvar"
                                valorEnviado: d => d.bairro
                                rotulo: "Bairro"
                                maximo: 60
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                        }
                        Linha {
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Campo {
                                id: municipio
                                participa: tela.visible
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
                                Layout.preferredWidth: Tema.medida.linhaDupla + Tema.e6
                                onEscolhido: tela.marcarAlterado()
                            }
                        }
                    }
                    Faixa {
                        RowLayout {
                            Layout.fillWidth: true
                            Text { text: "Contato"; font: Tema.letra.tituloCartao; color: Tema.tinta; Layout.fillWidth: true }
                            LinkAcao {
                                visible: celular.texto !== "" || telefone.texto !== ""
                                text: "Copiar telefone"
                                onClicked: (celular.texto ? celular : telefone).copiar()
                            }
                        }
                        Layout.fillWidth: true
                        preenchimento: tela.folga
                        espacamento: Tema.e2

                        Linha {
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Campo {
                                id: celular
                                sensivel: true
                                rotulo: "Celular / WhatsApp"
                                maximo: 20
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: telefone
                                sensivel: true
                                rotulo: "Telefone"
                                dica: "Opcional"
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
                }
                Nota {
                    visible: !tela.segundaParte
                    text: (tela.ficha && tela.ficha.atualizadoEm ? "Alterado" + (tela.ficha.atualizadoPor ? " por " + tela.ficha.atualizadoPor : "")
                          + " em " + tela.dataHora(tela.ficha.atualizadoEm) + ". " : "") + "As alterações ficam registradas no histórico."
                    font: Tema.letra.apoio
                    Layout.fillWidth: true
                }
                LinkAcao {
                    objectName: "segundaParteDaPessoa"
                    visible: !tela.segundaParte
                    text: cliente.checked ? "Carros, crediário e histórico" : "Observações e histórico"
                    Layout.alignment: Qt.AlignRight
                    onClicked: tela.mudarParte(true)
                }

                ColumnLayout {
                    visible: tela.segundaParte && cliente.checked
                    spacing: Tema.medida.entreCartoes
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Layout.columnSpan: tela.carroEmEdicao >= 0 ? corpo.columns : 1
                    Layout.alignment: Qt.AlignTop
                    Faixa {
                        Layout.fillWidth: true
                        preenchimento: tela.folga
                        espacamento: 0
                        RowLayout {
                            Layout.fillWidth: true
                            Layout.bottomMargin: Tema.e2
                            Text { text: "Carros"; font: Tema.letra.tituloCartao; color: Tema.tinta; Layout.fillWidth: true }
                            Botao {
                                text: "Adicionar carro"
                                icone: "mais"
                                tipo: "secundario"
                                pequeno: true
                                onClicked: tela.adicionarVeiculo()
                            }
                        }
                        Nota {
                            visible: !veiculos.count
                            text: "Nenhum carro. Com a placa, a busca acha o cliente pelo carro."
                            Layout.fillWidth: true
                        }
                        CabecalhoLista {
                            visible: veiculos.count > 0 && !Tema.estreito
                            colunasDaLista: [{titulo: "Placa", largura: Tema.medida.linhaDupla + Tema.e6}, {titulo: "Carro"}]
                            Layout.fillWidth: true
                        }
                        Repeater {
                            id: repVeiculos
                            model: veiculos
                            delegate: LinhaVeiculo {
                                Layout.fillWidth: true
                                editando: tela.carroEmEdicao === index
                                onEditar: tela.editarCarro(index)
                                onTerminar: tela.carroEmEdicao = -1
                                onMudou: (campo, valor) => {
                                    veiculos.setProperty(index, campo, valor)
                                    tela.marcarAlterado()
                                }
                                onRemover: {
                                    tela.carroEmEdicao = -1
                                    veiculos.remove(index)
                                    tela.marcarAlterado()
                                }
                            }
                        }
                    }
                    Faixa {
                        Layout.fillWidth: true
                        preenchimento: tela.folga
                        espacamento: Tema.e2
                        RowLayout {
                            Layout.fillWidth: true
                            Text { text: "Crediário"; font: Tema.letra.tituloCartao; color: Tema.tinta; Layout.fillWidth: true }
                            LinkAcao {
                                visible: !tela.nova
                                text: "Ver o que deve"
                                onClicked: ServicosDaTela.abrir("TelaReceber", { clienteInicial: tela.pessoaId })
                            }
                        }
                        Linha {
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Campo {
                                id: limite
                                rotulo: "Limite de crédito"
                                prefixo: "R$"
                                sensivel: true
                                numerico: true
                                maximo: 16
                                dica: "Sem limite"
                                Layout.fillWidth: true
                                Layout.preferredWidth: 0
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: diaVencimento
                                rotulo: "Dia do convênio"
                                numerico: true
                                maximo: 2
                                dica: "1 a 31"
                                Layout.fillWidth: true
                                Layout.preferredWidth: 0
                                onEditado: tela.marcarAlterado()
                            }
                        }
                        Nota {
                            text: "Passar do limite só gera aviso na venda. Com o dia do convênio, as parcelas vencem sempre nesse dia; sem ele, a cada 30 dias."
                            font: Tema.letra.apoio
                            Layout.fillWidth: true
                        }
                        RowLayout {
                            visible: !!tela.credito
                            Layout.fillWidth: true
                            Layout.minimumHeight: Tema.medida.rotuloValor
                            Text { text: "Em aberto"; font: Tema.letra.corpo; color: Tema.tintaSuave }
                            Text {
                                textFormat: Text.PlainText
                                text: "R$ " + Tema.valor(tela.credito?.emAberto)
                                color: Tema.acao
                                font: Tema.letra.tituloCartao
                                horizontalAlignment: Text.AlignRight
                                wrapMode: Text.Wrap
                                Layout.fillWidth: true
                            }
                        }
                        Nota {
                            visible: !!tela.credito?.vencidoDesde
                            text: "Vencido desde " + (tela.credito?.vencidoDesde || "") + " · R$ " + Tema.valor(tela.credito?.vencido)
                            color: Tema.erro
                            Layout.fillWidth: true
                        }
                        Nota {
                            visible: !!tela.credito?.disponivel
                            text: "Ainda pode comprar R$ " + Tema.valor(tela.credito?.disponivel)
                            Layout.fillWidth: true
                        }
                    }
                }
                ColumnLayout {
                    visible: tela.segundaParte
                    spacing: Tema.medida.entreCartoes
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Layout.columnSpan: cliente.checked && tela.carroEmEdicao < 0 ? 1 : corpo.columns
                    Layout.alignment: Qt.AlignTop
                    Faixa {
                        titulo: "Observações"
                        Layout.fillWidth: true
                        AreaTexto {
                            id: observacoes
                            participa: tela.visible
                            corretor: "pessoa_salvar"
                            valorEnviado: d => d.observacoes
                            dica: tela.papel === "fornecedor" ? "Ex.: vendedor João, entrega às terças" : "Ex.: mecânico, prefere peça original"
                            Layout.fillWidth: true
                            onEditado: tela.marcarAlterado()
                        }
                    }
                    Faixa {
                        visible: !tela.nova
                        titulo: "Histórico" + (tela.ficha?.compras ? " · " + tela.ficha.compras
                                + (tela.ficha.compras === 1 ? " compra lançada" : " compras lançadas") : "")
                        preenchimento: tela.folga
                        Layout.fillWidth: true
                        espacamento: Tema.e2
                        Nota {
                            visible: !historico.count
                            text: "Nada registrado ainda."
                        }
                        ColumnLayout {
                            visible: historico.count > 0
                            spacing: 0
                            Layout.fillWidth: true
                            CabecalhoLista {
                                visible: historico.emColunas
                                Layout.fillWidth: true
                                colunasDaLista: [{titulo:"Data", largura: historico.larguraData}, {titulo:"Usuário", largura: historico.usuario},
                                                {titulo:"Registro", largura: historico.registro}, {titulo:"Detalhe"}]
                            }
                            ListaBase {
                                id: historico
                                objectName: "historicoDaPessoa"
                                readonly property bool emColunas: !cliente.checked && !Tema.estreito
                                readonly property int larguraData: Tema.e5 * 9
                                readonly property int usuario: Tema.medida.linhaDupla * 2
                                readonly property int registro: Math.floor(width / 4)
                                Layout.fillWidth: true
                                Layout.preferredHeight: Math.min(rolagem.height * 0.6, contentHeight)
                                model: tela.historicoCompleto || tela.ficha?.historico || []
                                delegate: LinhaBase {
                                    id: evento
                                    required property var modelData
                                    required property int index
                                    ordemDaLinha: index
                                    duasLinhas: true
                                    recebeTrave: !!modelData.vendaId || !!modelData.compraId
                                    readonly property string quando: tela.dataHora(modelData.quando)
                                    readonly property string quem: modelData.usuario || "alguém"
                                    readonly property string oQue: Tema.sigiloTexto(modelData.descricao)
                                    readonly property string detalhes: (modelData.detalhes || []).map(d =>
                                        Tema.oculto && /^(CPF\/CNPJ|Limite de crédito):/.test(d)
                                            ? d.split(":")[0] + " · " + Tema.valor(d) : Tema.sigiloTexto(d)).join("\n")
                                    nomeDaLinha: [quando, quem, oQue, detalhes].join(", ")
                                    onAbriuLinha: {
                                        if (modelData.vendaId)
                                            ServicosDaTela.abrir("TelaVenda", { vendaId: modelData.vendaId })
                                        else if (modelData.compraId)
                                            ServicosDaTela.abrir("TelaCompra", { compraId: modelData.compraId })
                                    }
                                    component Dado: Text {
                                        textFormat: Text.PlainText
                                        color: evento.corDoTexto
                                        font: Tema.letra.corpo
                                        wrapMode: Text.Wrap
                                    }
                                    Dado { visible: historico.emColunas; text: evento.quando; Layout.preferredWidth: historico.larguraData }
                                    Dado { visible: historico.emColunas; text: evento.quem; Layout.preferredWidth: historico.usuario }
                                    Dado { visible: historico.emColunas; text: evento.oQue; Layout.preferredWidth: historico.registro }
                                    ColumnLayout {
                                        spacing: Tema.e1
                                        Layout.fillWidth: true
                                        Layout.minimumWidth: 0
                                        Dado { visible: !historico.emColunas; text: evento.quando + " · " + evento.quem; Layout.fillWidth: true }
                                        Dado { visible: !historico.emColunas; text: evento.oQue; font: Tema.letra.rotulo; Layout.fillWidth: true }
                                        Dado {
                                            visible: text !== ""
                                            text: evento.detalhes
                                            color: evento.corDoApoio
                                            font: Tema.letra.apoio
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
        if (ServicosDaTela.retornandoDeF11)
            return
        if (guiarAoAbrir) {
            // T081 F3: rascunho retomado: a guia acende no que falta; sem pendência, cursor no fim do documento.
            guiarAoAbrir = false
            Qt.callLater(() => {
                if (!ServicosDaTela.iniciarValidacaoProgressiva(tela, tela.pendenciasDeValidacao)) {
                    if (segundaParte)
                        rolagem.forceActiveFocus()
                    else
                        documento.focarNoFim()
                }
            })
            return
        }
        if (nova)
            documento.focar()
        else
            rolagem.forceActiveFocus()
    }
}
