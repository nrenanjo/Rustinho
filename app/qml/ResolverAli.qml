import QtQuick
import QtQuick.Layouts
import rustinho

// O dado que falta, pedido no próprio vão, sem sair da tela (dono, 29/12/2026): o troco, para abrir o caixa, ou o CNPJ ou o
// estado da loja. Grava só ele. Quem pede é a guia (Main.qml, pedirAli), que diz o que falta; daqui o fim volta por `aoAcabar`,
// sempre com a janelinha já fechada: "resolvido", "tela" (a pessoa preferiu a tela de sempre) ou "desistiu", com o que ela
// digitou. A senha do gerente nunca sai daqui.
Painel {
    id: pedido
    objectName: "resolverAli"
    readonly property var jeitos: ({
        troco: { titulo: "O caixa está fechado", porque: "Conte o troco da gaveta para abrir o caixa.",
                 gravar: "Abrir caixa", tela: "Abrir a tela do Caixa" },
        cnpj: { titulo: "Falta o CNPJ da loja", porque: "Ele separa as notas da loja das notas de fornecedores.",
                gravar: "Salvar", tela: "Abrir a tela de Configurações" },
        uf: { titulo: "Falta o estado da loja", porque: "Ele decide as regras de imposto das notas de compra.",
              gravar: "Salvar", tela: "Abrir a tela de Configurações" }
    })
    // O campo que falta e a exigência dele, como o núcleo os chama (requisito_conferir).
    property string oQueFalta: "troco"
    property string exigencia: ""
    property bool comSenha: false
    property string porque: ""
    readonly property var jeito: jeitos[oQueFalta]
    // A conferência fiscal aceita também o CPF; a importação de notas, não.
    readonly property bool aceitaCpf: exigencia === "loja.uf_cnpj"
    readonly property string digitado: oQueFalta === "uf" ? (estado.indice >= 0 ? estado.modelo[estado.indice] : "") : campo.texto
    property var aoAcabar: null
    // Uma por pedido: com a resposta perdida, repetir não grava duas vezes. A senha do gerente vale para ela.
    property string _chave: ""
    property string _fim: "desistiu"

    titulo: jeito.titulo
    subtitulo: porque || jeito.porque
    width: Math.min(Tema.medida.janelinhaSenha, Tema.largura - 24)

    function sabe(falta) { return jeitos[falta] !== undefined }
    function pedir(id, falta, pedeGerente, motivo, escrito, depois) {
        aoAcabar = null
        oQueFalta = falta
        exigencia = id
        comSenha = pedeGerente === true
        porque = motivo || ""
        aoAcabar = depois
        _chave = Api.novaChave()
        _fim = "desistiu"
        _limpar()
        if (falta === "uf") {
            const r = Api.chamar("ufs_listar")
            estado.modelo = r.ok ? r.dados.ufs : []
            estado.indice = estado.modelo.indexOf(escrito || "")
            naoDeu.text = r.ok ? "" : r.erro
        } else {
            campo.texto = escrito || ""
        }
        open()
        _focarNoCampo()
    }
    function _limpar() {
        campo.texto = ""
        campo.erro = ""
        estado.indice = -1
        estado.erro = ""
        naoDeu.text = ""
        bloco.comecarSenha()
    }
    function _focarNoCampo() {
        if (oQueFalta === "uf")
            estado.combo.forceActiveFocus()
        else
            campo.focar()
    }
    function _acabar(como) {
        _fim = como
        close()
    }
    onClosed: {
        const f = aoAcabar, escrito = digitado
        aoAcabar = null
        _limpar()
        if (f)
            f(_fim, escrito)
    }

    // O que não serve é dito antes de pedir a senha a alguém.
    function _naoServe() {
        if (oQueFalta === "uf")
            return digitado === "" ? "Escolha o estado da loja." : ""
        if (oQueFalta !== "cnpj")
            return ""
        const limpo = digitado.replace(/[^0-9A-Za-z]/g, "").toUpperCase()
        return limpo === "" ? "Digite o CNPJ da loja."
             : campo.cnpjValido(limpo) || (aceitaCpf && campo.cpfValido(limpo)) ? ""
             : campo.cpfValido(limpo) ? "Aqui precisa ser o CNPJ. O CPF não serve para importar notas."
             : "CNPJ inválido. Confira os números e as letras."
    }
    function _dizerNoCampo(erro) {
        (oQueFalta === "uf" ? estado : campo).erro = erro
        _focarNoCampo()
    }
    function gravar() {
        if (!opened || pedidoAperto !== 0)
            return
        naoDeu.text = ""
        const erro = _naoServe()
        if (erro !== "") {
            _dizerNoCampo(erro)
            return
        }
        const dados = oQueFalta === "troco" ? { valor: digitado } : { requisito: exigencia, [oQueFalta]: digitado }
        const salvar = () => _responder(oQueFalta === "troco" ? Api.gravar("caixa_abrir", dados, _chave)
                                                              : Api.gravar("loja_documentos_salvar", dados, _chave))
        if (!comSenha) {
            salvar()
            return
        }
        // A liberação do gerente só vale para estes dados, com esta chave.
        const comASenha = bloco.tomarSenha({ comando: "loja_documentos_salvar", dados: Api.comChave(dados, _chave) })
        if (comASenha)
            Api.chamarAperto(pedido, "gerente_liberar", comASenha, r => r.ok ? salvar() : bloco.recusarSenha(r))
    }
    function _responder(r) {
        if (r.ok) {
            _acabar("resolvido")
        } else if (r.campo === "gerente") {
            // Deixou de ser gerente com o pedido aberto, ou a liberação não vale mais.
            const jaPedia = comSenha
            comSenha = true
            if (jaPedia)
                bloco.recusarSenha({ erro: r.erro })
            else
                Qt.callLater(bloco.focarSenha)
        } else if (r.campo === oQueFalta || r.campo === "valorInicial") {
            _dizerNoCampo(r.erro)
        } else {
            // Já resolvido por outro caminho: segue.
            const agora = Api.chamar("requisito_conferir", { id: exigencia })
            if (agora.ok && agora.dados.satisfeito)
                _acabar("resolvido")
            else
                naoDeu.text = r.erro
        }
    }

    contentItem: ColumnLayout {
        spacing: 14
        MioloDaJanelinha {
            campoAVista: true
            Campo {
                id: campo
                objectName: "campoDoPedido"
                visible: pedido.oQueFalta !== "uf"
                readonly property bool eTroco: pedido.oQueFalta === "troco"
                rotulo: eTroco ? "Troco na gaveta" : "CNPJ da loja"
                prefixo: eTroco ? "R$" : ""
                dica: eTroco ? "0,00" : "00.000.000/0000-00"
                numerico: eTroco
                maiusculas: !eTroco
                maximo: 20
                conferir: eTroco ? "" : pedido.aceitaCpf ? "documento" : "cnpj"
                Layout.fillWidth: true
                // O Enter passa adiante, e não grava: o leitor de código também manda um.
                onConfirmado: {
                    if (pedido.comSenha)
                        bloco.focarSenha()
                    else
                        botaoGravar.forceActiveFocus(Qt.TabFocusReason)
                }
            }
            Selecao {
                id: estado
                objectName: "estadoDoPedido"
                visible: pedido.oQueFalta === "uf"
                rotulo: "Estado"
                modelo: []
                indice: -1
                Layout.fillWidth: true
            }
            BlocoDaSenha {
                id: bloco
                visible: pedido.comSenha
                Layout.fillWidth: true
                onSenhaConfirmada: pedido.gravar()
            }
        }
        TextoErro { id: naoDeu }
        RowLayout {
            spacing: Tema.estreito ? 2 : 12
            Layout.fillWidth: true
            LinkAcao {
                text: pedido.jeito.tela
                // O texto na linha dos campos.
                Layout.leftMargin: -leftPadding
                Layout.fillWidth: true
                Layout.preferredWidth: Math.ceil(implicitWidth)
                Layout.maximumWidth: Math.ceil(implicitWidth)
                onClicked: pedido._acabar("tela")
            }
            Item { Layout.fillWidth: true }
            Botao {
                id: botaoGravar
                text: pedido.jeito.gravar
                // Na janela estreita os dois só cabem lado a lado sem o desenho; um embaixo do outro, faltaria altura.
                icone: Tema.estreito ? "" : "check"
                onClicked: pedido.gravar()
                // O leitor de código passado de novo, com o botão em foco: o número volta ao campo, e o Enter dele não grava.
                Keys.onPressed: e => {
                    if (!campo.visible || !/^[0-9A-Za-z]$/.test(e.text) || (e.modifiers & (Qt.ControlModifier | Qt.AltModifier)))
                        return
                    e.accepted = true
                    if (!/[0-9]/.test(e.text) || !campo.receberNumero(e.text))
                        campo.focarNoFim()
                }
            }
        }
    }
}
