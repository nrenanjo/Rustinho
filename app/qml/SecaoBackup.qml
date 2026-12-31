import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import QtCore
import rustinho

// Backup nas Configurações: como está, senha, Google Drive, onde e quando,
// e restaurar. Tudo em faixas, sem abas.
ColumnLayout {
    id: secao
    spacing: Tema.medida.entreCartoes
    property var b: null
    property bool estavaOcupado: false
    property string onde: "computador"      // lista: "computador" ou "nuvem"
    property var nuvem: []
    property bool buscandoNuvem: false
    property bool todas: false
    onPedirSenhaDeChanged: {
        if (pedirSenhaDe)
            todas = true
        passoMudou()
    }
    property bool telaAlterada: false       // outra parte de Configurações tem algo por salvar (quem abre liga)
    property bool modoSeguro: false
    property bool comGuia: false
    // A guia abre a lista de cópias; ao terminar, a pessoa volta ao que via antes.
    property bool abertaPelaGuia: false
    onComGuiaChanged: {
        if (comGuia || !abertaPelaGuia)
            return
        abertaPelaGuia = false
        if (!pedirSenhaDe && !restaurando)
            todas = false
    }
    property var pedirSenhaDe: null         // cópia que pediu outra senha
    property var conflitoNota: null
    property var conferencias: []
    property var gerentesDoReparo: []
    property int tentativa: 0
    property string ofertaCopia: ""
    property bool ofertaAceita: false
    property bool restaurando: false
    property bool conectando: false
    readonly property bool diariaEnviada: !!b && !!b.driveNaVersao && !!b.drive && !!b.diariaConfirmada
                                           && b.situacao.nuvemErro === "" && !!b.situacao.nuvemUltimo

    // Os três ajustes como estão gravados. O que a pessoa mudou e ainda não salvou fica no campo.
    RascunhoDaTela.ComparacaoDaFicha { id: gravados }
    readonly property var campos: ({ pasta: pasta, hora: hora, dias: dias })
    readonly property bool mudou: gravados.mudou({ pasta: pasta.texto, hora: hora.texto, dias: dias.texto })

    // Põe nos campos o que está gravado. A releitura (de 1,5 em 1,5 s durante um backup) não toca no que a pessoa mudou;
    // `todos`: também esses, depois de salvar ou de descartar.
    function mostrarAjustes(todos) {
        const agora = { pasta: b.pasta, hora: b.hora, dias: b.dias }
        const antes = gravados.base
        for (const k in campos) {
            if (todos === true || !antes || (agora[k] !== antes[k] && gravados.iguais(antes[k], campos[k].texto, k)))
                campos[k].texto = agora[k]
        }
        gravados.fixar(agora)
    }
    function descartar() {
        pasta.erro = ""; hora.erro = ""; dias.erro = ""
        if (b)
            mostrarAjustes(true)
    }

    // Com ajuste por salvar, esta parte continua montada enquanto a pessoa olha outra; ao voltar, a situação é relida.
    property bool saiuDeVista: false
    onVisibleChanged: {
        if (!visible) {
            todas = false
            if (esperaRestaurar && senhaOutra)
                limparConferencia()
            if (confirmarRestauracao && confirmarRestauracao.visible) {
                confirmarRestauracao.aoConfirmar = null
                confirmarRestauracao.close()
                confirmarRestauracao.titulo = ""
                confirmarRestauracao.mensagem = ""
            }
            saiuDeVista = b !== null
        } else if (saiuDeVista) {
            saiuDeVista = false
            // A lista do Google Drive é a de antes, e buscá-la segura a janela (sem internet, por até um minuto): volta a mostrar
            // os deste computador, que estão em dia, e tocar no Google Drive busca de novo.
            onde = "computador"
            carregar()
        }
    }

    function carregar(automatica) {
        const r = Api.chamar("backup_ler", { semRenovar: automatica === true })
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        const antes = estavaOcupado
        b = r.dados
        estavaOcupado = b.ocupado
        if (antes && !b.ocupado && conectando) {
            conectando = false
            if (b.drive)
                ServicosDaTela.avisar(diariaEnviada ? "Google Drive conectado. O backup mais novo já foi para lá."
                                                   : "Google Drive conectado.", "ok")
            else
                ServicosDaTela.avisar("Não deu para conectar: " + (b.situacao.nuvemErro || "o navegador foi fechado antes de permitir."), "erro")
        } else if (antes && !b.ocupado) {
            if (b.situacao.erro)
                ServicosDaTela.avisar("O backup não deu certo: " + b.situacao.erro, "erro")
            else if (b.nuvem && b.situacao.nuvemErro)
                ServicosDaTela.avisar("Backup feito no computador, mas não foi para o Google Drive: " + b.situacao.nuvemErro, "erro")
            else {
                ServicosDaTela.avisar("Backup feito e conferido.", "ok")
                if (onde === "nuvem" && b.nuvem)
                    buscarNuvem(true)
            }
        }
        mostrarAjustes()
    }

    // O F2 do alto chama salvar e diz o que falta nas outras partes.
    // `depois(salvou)`: opcional, para quem está salvando mais de uma parte.
    function salvar(depois) {
        pasta.erro = ""; hora.erro = ""; dias.erro = ""
        ServicosDaTela.chamarGerente("backup_salvar", { pasta: pasta.texto, hora: hora.texto, dias: dias.texto }, r => {
            if (r.ok) {
                b = r.dados
                mostrarAjustes(true)
                ServicosDaTela.avisar("Ajustes do backup salvos.", "ok")
            } else if (campos[r.campo]) {
                campos[r.campo].erro = r.erro
            }
            // Quem não é gerente e fechou a senha: a recusa é a do gerente. O erro que não é de um campo, quem salva diz.
            depois(r.ok, r.campo === "gerente" || r.campo === "precos", campos[r.campo] ? "" : r.erro)
        })
    }

    function agora() {
        ServicosDaTela.chamarGerente("backup_agora", {}, r => {
            if (!r.ok) {
                ServicosDaTela.avisar(r.erro, "erro")
                return
            }
            estavaOcupado = true
            b = r.dados
            b.ocupado = true
        })
    }

    function conectar() {
        ServicosDaTela.chamarGerente("backup_conectar_drive", {}, r => {
            if (!r.ok) {
                ServicosDaTela.avisar(r.erro, "erro")
                return
            }
            estavaOcupado = true
            conectando = true
            carregar()
        })
    }

    function desligar() {
        ServicosDaTela.confirmar("Parar de mandar para o Google Drive?",
                         "As cópias que já estão lá continuam lá. As novas ficam só neste computador.",
                         "Parar", () => ServicosDaTela.chamarGerente("backup_desligar_drive", {}, r => {
                             if (r.ok)
                                 b = r.dados
                         }), "perigo")
    }

    // `deNovo`: a lista já está à vista e se põe em dia sozinha, porque um backup daqui acabou de ir para lá. Sem resposta,
    // fica a que estava. De tempos em tempos, ou ao voltar a esta parte, não: a busca segura a janela enquanto dura.
    function buscarNuvem(deNovo) {
        onde = "nuvem"
        buscandoNuvem = true
        Qt.callLater(() => {
            const r = Api.chamar("backup_nuvem_lista")
            buscandoNuvem = false
            if (r.ok)
                nuvem = r.dados
            else if (deNovo !== true) {
                // Sem a lista, volta a mostrar os deste computador: tocar de novo no Google Drive tenta outra vez.
                nuvem = []
                onde = "computador"
                ServicosDaTela.avisar(r.erro, "erro")
            }
        })
    }

    function caminhoDe(url) {
        return Api.caminho(url.toString())
    }

    // "caixa1" → "Caixa 1"
    function nomeCaixa(t) {
        const m = String(t).match(/^(.*?)(\d+)$/)
        const base = m ? m[1] + " " + m[2] : String(t)
        return base.charAt(0).toUpperCase() + base.slice(1)
    }

    function tamanho(bytes) {
        if (bytes < 1024 * 1024)
            return Math.max(1, Math.round(bytes / 1024)) + " KB"
        return (bytes / 1024 / 1024).toFixed(1).replace(".", ",") + " MB"
    }

    function quando(iso) {
        if (!iso)
            return ""
        const d = new Date(iso)
        const hoje = new Date()
        const ontem = new Date(); ontem.setDate(hoje.getDate() - 1)
        const hm = Qt.formatTime(d, "HH:mm")
        if (d.toDateString() === hoje.toDateString())
            return "hoje às " + hm
        if (d.toDateString() === ontem.toDateString())
            return "ontem às " + hm
        return Qt.formatDateTime(d, "dd/MM/yyyy") + " às " + hm
    }

    Dialogo {
        id: confirmarRestauracao
        opacity: Api.consultasSuspensas ? 0 : 1
    }
    function perguntarRestaurar(c) {
        if (!visible || !ServicosDaTela.podeGerente("backup", true, true))
            return
        let msg = "Os dados deste caixa voltarão ao que eram em " + c.quando + ". "
        msg += modoSeguro ? "A cópia dos dados com problema fica só para o suporte. Você não poderá usá-la para desfazer a restauração."
                          : "Antes, o Rustinho guarda uma cópia dos dados atuais. Ela fica na lista como “antes de restaurar”."
        if (modoSeguro && ajustesPendentes())
            msg += "\n\nHá mudanças por salvar. Anote o que digitou antes de continuar."
        if (!modoSeguro && b && b.sincronizacao)
            msg += "\n\nCom a troca de dados ligada, este caixa pode receber de novo as mudanças guardadas nos outros caixas."
        confirmarRestauracao.perguntar("Restaurar o backup de " + c.quando + "?", msg, "Continuar", () => {
            if (!secao.visible || !ServicosDaTela.podeGerente("backup", true, true))
                return
            // Restaurar sempre pede a senha de um gerente.
            secao.limparConferencia()
            secao.pedirSenhaDe = c
            senhaOutra.texto = ""
            senhaOutra.erro = ""
            if (!secao.comGuia)
                senhaOutra.focar()
        }, "perigo")
    }

    // O núcleo manda as mais novas primeiro. A cópia feita para desfazer outra restauração não é uma indicação.
    signal passoMudou()
    readonly property int indicada: b && onde === "computador" ? b.lista.findIndex(c => !c.antes) : -1
    property Item botaoIndicado: null
    function alvoRestaurar() {
        if (!b)
            return null
        if (pedirSenhaDe)
            return senhaOutra
        if (tentarDeNovo.visible)
            return tentarDeNovo
        // As cópias e o "Abrir outro arquivo" ficam na lista, que a guia abre.
        if (!todas)
            abertaPelaGuia = todas = true
        return indicada < 0 ? outroArquivo : botaoIndicado
    }
    function orientacaoRestaurar() {
        if (pedirSenhaDe)
            return "Digite a senha de um gerente e toque em Restaurar."
        if (tentarDeNovo.visible)
            return "A restauração parou no meio. Toque em Tentar de novo."
        return indicada < 0 ? "Toque em Abrir outro arquivo e escolha uma cópia segura."
                           : "Confira a cópia mais nova e toque em Restaurar."
    }

    // A seta e o Esc das Configurações desistem primeiro da restauração que
    // espera a senha (o botão "Cancelar" saiu na correção definitiva do
    // botão de retorno, 07/11/2026). true = desistiu (fica na tela).
    function aoEsc() {
        if (secao.restaurando)
            return false
        if (!secao.pedirSenhaDe) {
            // Na guia, a seta não para no resumo: volta para onde a pessoa estava.
            if (!todas || comGuia)
                return false
            todas = false
            abrirCopias.forceActiveFocus()
            return true
        }
        limparConferencia()
        return true
    }

    function esquecerOferta() {
        ofertaCopia = ""
        ofertaAceita = false
    }
    Component.onDestruction: esquecerOferta()

    function limparConferencia() {
        esquecerOferta()
        tentativa++
        conflitoNota = null
        conferencias = []
        gerenteDoReparo.limparEscolha()
        gerentesDoReparo = []
        gerenteDoReparo.indice = -1
        secao.pedirSenhaDe = null
        esperaRestaurar.senhaUsada = ""
        esperaRestaurar.codigo = ""
        if (esperaRestaurar.running) {
            esperaRestaurar.stop()
            restaurando = false
        }
        senhaOutra.texto = ""
        senhaOutra.erro = ""
    }

    function escolherHistorico(origem) {
        if (!conflitoNota || restaurando || !visible)
            return
        if (conflitoNota.sugestao !== "manual" && conflitoNota.sugestao !== origem)
            return
        conferencias = conferencias.concat([{revisao: conflitoNota.revisao, origem, conferiSefaz: true}])
        conflitoNota = null
        senhaOutra.focar()
    }

    function ajustesPendentes() {
        return mudou || telaAlterada
    }

    function confirmarLimite(c, codigo, mensagem) {
        const inicio = tentativa
        ofertaCopia = codigo
        ofertaAceita = false
        ServicosDaTela.confirmarComManter("Restaurar só a cópia do dia?", mensagem, "Restaurar a cópia", () => {
            if (codigo !== secao.ofertaCopia || inicio !== secao.tentativa || !secao.visible || secao.pedirSenhaDe !== c)
                return
            secao.ofertaAceita = true
            secao.restaurar(c, senhaOutra.texto)
        }, "perigo", "Manter dados atuais", () => {
            if (codigo === secao.ofertaCopia)
                secao.esquecerOferta()
        })
    }

    function restaurar(c, senhaDigitada) {
        if (restaurando || conflitoNota || !visible || !c || c !== pedirSenhaDe)
            return
        if (ofertaCopia && !ofertaAceita)
            return
        if (c.nuvem && ajustesPendentes()) {
            esquecerOferta()
            ServicosDaTela.avisar("Salve as configurações antes de restaurar. O que você digitou continua aqui.", "erro")
            return
        }
        restaurando = true
        esperaRestaurar.codigo = ofertaCopia
        esperaRestaurar.copia = c
        esperaRestaurar.senhaUsada = senhaDigitada
        esperaRestaurar.start()
    }

    Timer {
        id: esperaRestaurar
        property var copia: null
        property string senhaUsada: ""
        property string codigo: ""
        interval: 120
        onTriggered: {
            const c = esperaRestaurar.copia
            const inicio = secao.tentativa
            const senha = esperaRestaurar.senhaUsada
            esperaRestaurar.senhaUsada = ""
            if (!c.nuvem)
                senhaOutra.texto = ""
            // Demorada (baixar do Drive, conferir, restaurar): roda à parte,
            // com a tela de espera (0.9.15).
            const pedido = { arquivo: c.nuvem ? c.nome : c.caminho, nuvem: !!c.nuvem,
                             senha, conferencias: secao.conferencias }
            if (c.nuvem && esperaRestaurar.codigo)
                pedido.confirmarCopia = esperaRestaurar.codigo
            esperaRestaurar.codigo = ""
            if (secao.gerentesDoReparo.length)
                Api.comGerenteEscolhido(pedido, secao.gerentesDoReparo, gerenteDoReparo.indice)
            ServicosDaTela.chamarGerenteDemorado("backup_restaurar", pedido, "Restaurando o backup…", r => {
                secao.restaurando = false
                if (r.ok) {
                    secao.ofertaCopia = ""
                    secao.limparConferencia()
                    // A troca dispensa os erros da tela anterior e a fila deles.
                    // O resultado desta restauração pertence à entrada.
                    if (r.dados?.reabrir)
                        ServicosDaTela.pedirReabertura()
                    ServicosDaTela.atualizarEstado()
                    ServicosDaTela.trocarPara("TelaEntrar")
                    if (!r.dados?.reabrir)
                        ServicosDaTela.avisar("Backup de " + c.quando + " restaurado. Entre de novo.", "ok")
                    return
                }
                const prefixo = "confirmarCopia:"
                const pergunta = c.nuvem && typeof r.campo === "string" && r.campo.startsWith(prefixo)
                        && r.campo.length > prefixo.length
                if (inicio !== secao.tentativa || !secao.visible)
                    return
                // Só outro clique tenta de novo. A diária e as mudanças locais
                // serão conferidas no serviço, inclusive depois de uma espera.
                if (r.campo !== "copiaOcupada" && r.campo !== "ocupado")
                    secao.esquecerOferta()
                if (pergunta) {
                    secao.confirmarLimite(c, r.campo, r.erro)
                    return
                }
                if (r.campo === "gerenteReparo") {
                    secao.gerentesDoReparo = Api.gerentesParaEscolher()
                    gerenteDoReparo.indice = -1
                    senhaOutra.erro = r.erro
                    gerenteDoReparo.forceActiveFocus(Qt.TabFocusReason)
                    return
                }
                if (r.campo && r.campo.startsWith("notaFiscal.")) {
                    const partes = r.campo.split(".")
                    if (partes.length === 3 && ["copia", "computador", "manual"].includes(partes[1])) {
                        secao.conflitoNota = { revisao: partes[2], sugestao: partes[1], aviso: r.erro }
                        return
                    }
                }
                if (r.campo === "senha") {
                    secao.pedirSenhaDe = c
                    senhaOutra.erro = senha !== "" ? r.erro : ""
                    senhaOutra.focar()
                    return
                }
                ServicosDaTela.avisar(r.erro, "erro")
                secao.carregar()
            })
        }
    }

    // Consulta local. Não renova a autorização nem altera o que está sendo digitado.
    function atualizarConferencia() {
        const r = Api.chamar("backup_ler", { soProtecao: true, semRenovar: true })
        if (r.ok)
            b = Object.assign({}, b, {
                protecao: r.dados.protecao, avisoConferencia: r.dados.avisoConferencia,
                loteErro: r.dados.loteErro, reconectar: !!r.dados.reconectar,
                diariaConfirmada: !!r.dados.diariaConfirmada,
                situacao: Object.assign({}, b.situacao, {
                    nuvemErro: r.dados.nuvemErro ?? b.situacao.nuvemErro,
                    nuvemUltimo: r.dados.nuvemUltimo ?? b.situacao.nuvemUltimo
                })
            })
    }

    Timer {
        interval: 30000
        repeat: true
        running: secao.visible && !!secao.b && !!secao.b.driveNaVersao && !!secao.b.nuvem
                 && !secao.b.ocupado && !secao.restaurando
        onTriggered: secao.atualizarConferencia()
    }

    Timer {
        interval: 1500
        repeat: true
        running: !!secao.b && secao.b.ocupado && secao.visible
        onTriggered: secao.carregar(true)
    }

    FolderDialog {
        id: escolherPasta
        title: "Onde guardar os backups"
        onAccepted: pasta.texto = secao.caminhoDe(selectedFolder)
    }

    FileDialog {
        id: escolherArquivo
        title: "Escolha um backup do Rustinho (.rbk)"
        currentFolder: StandardPaths.standardLocations(StandardPaths.HomeLocation)[0]
        nameFilters: ["Backup do Rustinho (*.rbk)", "Todos os arquivos (*)"]
        onAccepted: {
            const caminho = secao.caminhoDe(selectedFile)
            const nome = caminho.substring(Math.max(caminho.lastIndexOf("/"), caminho.lastIndexOf("\\")) + 1)
            const m = nome.match(/^rustinho-(\d{4})(\d{2})(\d{2})-(\d{2})(\d{2})/)
            const q = m ? m[3] + "/" + m[2] + "/" + m[1] + " " + m[4] + ":" + m[5] : nome
            secao.perguntarRestaurar({ nome: nome, caminho: caminho, quando: q, nuvem: false })
        }
    }

    // ---------------- Restauração interrompida ----------------
    // M6 da R1 da 008 (ES-3 (a), decisão do proprietário de 26/11/2026): os dois
    // caminhos, pela confirmação e pela senha de um gerente de sempre.
    Faixa {
        id: restauracaoInterrompida
        readonly property bool ehAviso: true
        ProtecaoAviso { parent: restauracaoInterrompida }
        objectName: "faixaRestauracaoInterrompida"
        visible: !!secao.b && !!secao.b.interrompida
        titulo: "A restauração parou no meio"
        color: Tema.cartaoDestaque
        Layout.fillWidth: true
        Nota {
            text: secao.b && secao.b.interrompida && secao.b.interrompida.terminouAgora
                  ? "A restauração foi interrompida e terminou ao abrir. Nada foi perdido: os dados de antes estão guardados."
                    + (secao.b.interrompida.voltar ? " Voltar aos dados de antes desfaz o que foi feito depois de "
                                                      + secao.b.interrompida.voltar.quando + "." : "")
                  : "A restauração não terminou. Nada foi perdido: os dados de antes estão guardados."
            Layout.fillWidth: true
        }
        // B6 da R4 da 008: sem nenhum dos dois caminhos (a cópia era do Drive e não há a de antes), o caminho é a lista.
        Nota {
            visible: !!secao.b && !!secao.b.interrompida && !secao.b.interrompida.tentar && !secao.b.interrompida.voltar
            text: "Para restaurar, escolha uma cópia na lista abaixo."
            Layout.fillWidth: true
        }
        RowLayout {
            spacing: Tema.e3
            Botao {
                id: tentarDeNovo
                text: "Tentar de novo"
                visible: !!secao.b && !!secao.b.interrompida && !!secao.b.interrompida.tentar
                enabled: !secao.restaurando
                onClicked: secao.perguntarRestaurar(secao.b.interrompida.tentar)
            }
            Botao {
                text: "Voltar aos dados de antes"
                tipo: "secundario"
                visible: !!secao.b && !!secao.b.interrompida && !!secao.b.interrompida.voltar
                enabled: !secao.restaurando
                onClicked: secao.perguntarRestaurar(secao.b.interrompida.voltar)
            }
        }
    }

    // ---------------- Como está ----------------
    Faixa {
        id: situacaoBackup
        objectName: "situacaoBackup"
        preenchimento: Tema.e4
        visible: !secao.todas
        readonly property bool ehAviso: true
        ProtecaoAviso { parent: situacaoBackup; visible: parent.comErro || !!(secao.b && secao.b.nuvem && (secao.b.situacao.nuvemErro || (secao.b.protecao && secao.b.protecao.nivel === 'critico'))) }
        readonly property bool comErro: !!secao.b && secao.b.situacao.erro !== ""
        color: comErro ? Tema.cartaoDestaque : Tema.cartao
        Layout.fillWidth: true
        Linha {
            spacing: Tema.medida.entreCartoes
            Layout.fillWidth: true
            ColumnLayout {
                spacing: Tema.e2
                Layout.fillWidth: true
                Text {
                    text: !secao.b ? "" : secao.b.situacao.ultimo
                          ? "Último backup " + secao.quando(secao.b.situacao.ultimo)
                          : "Ainda não teve nenhum backup"
                    textFormat: Text.PlainText
                    color: Tema.tinta
                    font.family: Tema.titulo
                    font.weight: Font.Bold
                    font.pixelSize: Tema.letra.numero.pixelSize
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                }
                Repeater {
                    model: !secao.b ? [] : [
                        { ok: secao.b.situacao.erro === "" && secao.b.situacao.ultimo !== "",
                          ruim: secao.b.situacao.erro !== "",
                          texto: secao.b.situacao.erro !== ""
                                 ? "No computador: " + secao.b.situacao.erro
                                 : secao.b.situacao.ultimo
                                   ? "No computador: conferido, " + secao.tamanho(secao.b.situacao.ultimoTamanho)
                                   : "No computador: o primeiro sai hoje, às " + secao.b.hora + " ou ao fechar o Rustinho" },
                        { ok: secao.diariaEnviada,
                          ruim: secao.b.nuvem && secao.b.situacao.nuvemErro !== "",
                          texto: !secao.b.driveNaVersao ? "No Google Drive: indisponível nesta Beta"
                                 : !secao.b.nuvem ? "No Google Drive: desligado"
                                 : secao.b.situacao.nuvemErro !== "" ? "No Google Drive: " + secao.b.situacao.nuvemErro
                                 : secao.diariaEnviada ? "No Google Drive: enviado " + secao.quando(secao.b.situacao.nuvemUltimo)
                                 : secao.b.situacao.nuvemUltimo ? "No Google Drive: aguardando confirmação da cópia do dia"
                                 : "No Google Drive: esperando o primeiro envio" }
                    ].concat(!secao.b.nuvem || !secao.b.protecao ? [] : [
                        // E7-4 (P-10, decisão do proprietário de 26/11/2026): nunca "em dia" sem a prova do Google Drive.
                        { ok: secao.b.protecao.nivel === "em_dia",
                          ruim: secao.b.protecao.nivel === "critico",
                          texto: secao.b.avisoConferencia
                                 ? (secao.b.protecao.nivel === "critico" ? "Crítico. " : "Atenção. ") + secao.b.avisoConferencia
                                   + (secao.b.loteErro ? " " + secao.b.loteErro : "")
                                 : secao.b.protecao.nivel === "em_dia"
                                 ? "Proteção contínua: em dia (as mudanças feitas neste computador estão no Google Drive, conferidas)"
                                 : (secao.b.protecao.nivel === "critico" ? "Proteção contínua: atrasada há mais de um dia"
                                                                          : "Proteção contínua: pendente")
                                   + (secao.b.protecao.desde ? " desde " + secao.quando(secao.b.protecao.desde) : "")
                                   + " (" + secao.b.protecao.pendentes
                                   + (secao.b.protecao.pendentes === 1 ? " mudança feita neste computador ainda não está" : " mudanças feitas neste computador ainda não estão")
                                   + " no Google Drive)"
                                   + (secao.b.loteErro ? ". " + secao.b.loteErro : ". O Rustinho manda sozinho: as mudanças novas a cada minuto, e as de antes da proteção contínua na cópia do dia.") }
                    ])
                    delegate: RowLayout {
                        required property var modelData
                        spacing: Tema.e2
                        Layout.fillWidth: true
                        Rectangle {
                            width: Tema.e5 / 2; height: width; radius: width / 2
                            color: modelData.ruim ? Tema.vermelho : modelData.ok ? Tema.verdeEscuro : Tema.apagado
                            Layout.alignment: Qt.AlignTop
                            Layout.topMargin: Tema.e2
                        }
                        Text {
                            text: modelData.texto
                            textFormat: Text.PlainText
                            color: modelData.ruim ? Tema.vermelho : Tema.tinta
                            font.family: Tema.texto
                            font.pixelSize: Tema.letra.corpo.pixelSize
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                    }
                }
                Nota {
                    visible: !!secao.b && !!secao.b.limpezaSuspensa
                    readonly property bool ehAviso: true
                    ProtecaoAviso {}
                    text: "As cópias continuam. A limpeza parou porque este computador ficou mais de 7 dias sem backup ou há uma cópia com data futura. Confira a data e a hora e toque em “Retomar limpeza”."
                    Layout.fillWidth: true
                }
                Botao {
                    text: "Retomar limpeza"
                    visible: !!secao.b && !!secao.b.limpezaSuspensa
                    enabled: !!secao.b && !secao.b.ocupado
                    onClicked: {
                        const pausa = secao.b.pausaLimpeza
                        ServicosDaTela.confirmar("Data e hora conferidas?",
                            "A partir da próxima cópia, o Rustinho volta a limpar os backups antigos conforme o prazo de guarda.",
                            "Retomar limpeza", () => {
                                ServicosDaTela.chamarGerente("backup_salvar", {retomarLimpeza: pausa}, r => {
                                    if (r.ok)
                                        secao.b = r.dados
                                    else
                                        ServicosDaTela.avisar(r.erro, "erro")
                                })
                            })
                    }
                }
                Nota {
                    visible: !!secao.b && secao.b.ocupado
                    text: secao.b ? (secao.b.fazendo || "Trabalhando…") : ""
                    color: Tema.azulEscuro
                    Layout.fillWidth: true
                }
            }
            Botao {
                // O lugar dele para os roteiros (GEO:).
                objectName: "fazerBackupAgora"
                text: secao.b && secao.b.ocupado ? "Aguarde…" : "Fazer backup agora"
                icone: "check"
                enabled: !!secao.b && !secao.b.ocupado
                Layout.alignment: Qt.AlignVCenter
                onClicked: secao.agora()
            }
        }
    }

    ColunasConfig {
        visible: !secao.todas
        ColumnLayout {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignTop
            Layout.preferredWidth: 1
            spacing: Tema.medida.entreCartoes
            // ---------------- Proteção ----------------
            Faixa {
                id: protecaoBackup
                objectName: "protecaoBackup"
                readonly property bool ehAviso: true
                ProtecaoAviso { parent: protecaoBackup.notaDoSubtitulo; visible: !!secao.b && !secao.b.temSenha }
                titulo: "Proteção"
                subtitulo: secao.b && secao.b.temSenha ? "trancado · senha ou código de um gerente" : "ainda sem trancar"
                color: secao.b && !secao.b.temSenha ? Tema.cartaoDestaque : Tema.cartao
                Layout.fillWidth: true
                Nota {
                    readonly property bool ehAviso: true
                    ProtecaoAviso { visible: !!secao.b && !secao.b.temSenha }
                    text: secao.b && secao.b.temSenha
                          ? "Os backups saem trancados. Use a senha ou o código que um gerente tinha na data do backup. Neste caixa, a senha atual de um gerente também pode abrir a cópia."
                          : "Os backups ficam trancados assim que um gerente entrar no Rustinho. Até lá, ficam só neste computador."
                    Layout.fillWidth: true
                }
                Text {
                    readonly property bool ehAviso: true
                    ProtecaoAviso {}
                    text: "A proteção é a senha ou o código de um gerente. Prefira uma frase com pelo menos 12 caracteres para a senha. Guarde o código longe do computador."
                    color: Tema.vermelho
                    font.family: Tema.texto
                    font.weight: Font.DemiBold
                    font.pixelSize: Tema.letra.apoio.pixelSize
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
            }

            // ---------------- Google Drive (celular: quem manda é o computador) ----------------
            Faixa {
                visible: Tema.celular
                titulo: "Google Drive"
                subtitulo: "fica com os computadores da loja"
                corTitulo: Tema.azulEscuro
                Layout.fillWidth: true
                Nota {
                    text: "No celular, o backup fica guardado no próprio aparelho. Um computador da loja guarda as cópias de todos os dados, os do celular também."
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
            }

            // ---------------- Google Drive ----------------
            Faixa {
                visible: !Tema.celular
                titulo: "Google Drive"
                id: faixaDrive
                objectName: "driveBackup"
                readonly property bool ehAviso: true
                ProtecaoAviso { parent: faixaDrive.notaDoSubtitulo; visible: !!secao.b && !secao.b.driveNaVersao }
                subtitulo: !secao.b ? "" : !secao.b.driveNaVersao ? "indisponível nesta Beta"
                           : secao.b.drive ? "conectado · pasta “Rustinho Backup”" : "cópia fora da loja, de graça"
                corTitulo: Tema.azulEscuro
                Layout.fillWidth: true

                // 0. DRV-BETA (decisão do proprietário de 27/11/2026): a 0.9.19 Beta sai sem o Google Drive.
                Nota {
                    readonly property bool ehAviso: true
                    ProtecaoAviso {}
                    objectName: "driveForaDaVersao"
                    visible: !!secao.b && !secao.b.driveNaVersao
                    text: "O Google Drive está indisponível nesta Beta. As cópias continuam neste computador e no pen drive."
                    Layout.fillWidth: true
                }

                // 1. Falta o rclone.
                ColumnLayout {
                    visible: !!secao.b && secao.b.driveNaVersao && !secao.b.rclone
                    spacing: Tema.e2
                    Layout.fillWidth: true
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        text: Qt.platform.os === "windows"
                              ? "Falta o programa que leva os arquivos até o Drive. Ele vem com o instalador: instale o Rustinho de novo (os dados ficam)."
                              : "Falta um programa grátis que leva os arquivos até o Drive. Abra o terminal, cole a linha abaixo e digite a sua senha do computador:"
                        Layout.fillWidth: true
                    }
                    Linha {
                        visible: Qt.platform.os !== "windows"
                        spacing: Tema.e2
                        Rectangle {
                            color: Tema.papel
                            radius: Tema.raioCampo
                            implicitWidth: comando.implicitWidth + 2 * Tema.medida.entreNumeros
                            implicitHeight: comando.implicitHeight + Tema.e4
                            TextEdit {
                                id: comando
                                anchors.centerIn: parent
                                text: "sudo pacman -S rclone"
                                readOnly: true
                                selectByMouse: true
                                color: Tema.tinta
                                font.family: Tema.texto
                                font.pixelSize: Tema.letra.corpo.pixelSize
                            }
                        }
                        Botao {
                            text: "Copiar"
                            tipo: "secundario"
                            onClicked: {
                                comando.selectAll()
                                comando.copy()
                                comando.deselect()
                                ServicosDaTela.avisar("Copiado.", "ok")
                            }
                        }
                        Botao {
                            text: "Já instalei"
                            tipo: "secundario"
                            onClicked: secao.carregar()
                        }
                    }
                }

                // 2. Instalado, falta conectar.
                ColumnLayout {
                    visible: !!secao.b && secao.b.driveNaVersao && secao.b.rclone && !secao.b.drive
                    spacing: Tema.e2
                    Layout.fillWidth: true
                    Nota {
                        text: "Clique em conectar: o navegador abre, você entra na sua conta do Google e clica em \"Permitir\". "
                              + "O Rustinho não vê a sua senha do Google e só enxerga os arquivos que ele mesmo mandar."
                        Layout.fillWidth: true
                    }
                    Linha {
                        Layout.fillWidth: true
                        spacing: Tema.e3
                        Botao {
                            text: secao.b && secao.b.ocupado ? "Esperando o navegador…" : "Conectar ao Google Drive"
                            enabled: !!secao.b && secao.b.temSenha && !secao.b.ocupado
                            onClicked: secao.conectar()
                        }
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            visible: !!secao.b && !secao.b.temSenha
                            text: "Um gerente precisa entrar no Rustinho antes (para os backups saírem trancados)."
                            color: Tema.vermelho
                            font.pixelSize: Tema.letra.apoio.pixelSize
                        }
                    }
                }

                // 3a. Conectado, mas a conexão venceu (A2 da R1 da 008; 12.1-c (a): só o gerente reconecta).
                ColumnLayout {
                    visible: !!secao.b && secao.b.drive && !!secao.b.reconectar
                    spacing: Tema.e2
                    Layout.fillWidth: true
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        text: "A conexão com o Google Drive venceu. Clique em reconectar: o navegador abre, você entra na conta "
                              + "do Google e clica em \"Permitir\". As vendas continuam normalmente enquanto isso."
                        Layout.fillWidth: true
                    }
                    Botao {
                        text: secao.b && secao.b.ocupado ? "Esperando o navegador…" : "Reconectar ao Google Drive"
                        enabled: !!secao.b && !secao.b.ocupado
                        onClicked: secao.conectar()
                    }
                }

                // 3. Conectado.
                Linha {
                    visible: !!secao.b && secao.b.drive
                    spacing: Tema.e3
                    Layout.fillWidth: true
                    ColumnLayout {
                        spacing: Tema.e2
                        Layout.fillWidth: true
                        Nota {
                            text: "Cada backup do dia também vai para o seu Drive, trancado (abre com a senha de um gerente). Lá ficam os mesmos " + (secao.b ? secao.b.dias : "") + " dias."
                            Layout.fillWidth: true
                        }
                        // T009 da 008 (a decisão do proprietário de 27/11/2026: na Beta, a recuperação é só a cópia do dia).
                        Nota {
                            objectName: "limiteDaRecuperacao"
                            text: "Para recuperar a loja, ela volta como estava na última cópia do dia. As mudanças de cada minuto ficam guardadas no Google Drive, mas nesta versão não entram na recuperação."
                            Layout.fillWidth: true
                        }
                    }
                    Botao {
                        text: "Parar de mandar"
                        tipo: "secundario"
                        onClicked: secao.desligar()
                    }
                }
            }
        }
        // ---------------- Onde e quando ----------------
        Faixa {
            titulo: "Onde e quando"
            subtitulo: Tema.celular ? "neste aparelho" : "neste computador"
            Layout.fillWidth: true
            objectName: "ondeQuandoBackup"
            espacamento: Tema.e3
            Layout.alignment: Qt.AlignTop
            Layout.preferredWidth: 1
            Campo {
                id: pasta
                rotulo: "Pasta dos backups"
                maximo: 500
                Layout.fillWidth: true
            }
            Linha {
                spacing: Tema.e3
                Layout.fillWidth: true
                Campo {
                    id: hora
                    rotulo: "Horário do backup"
                    dica: "18:00"
                    maximo: 5
                    Layout.fillWidth: true
                }
                Campo {
                    id: dias
                    rotulo: "Guardar"
                    sufixo: "dias"
                    numerico: true
                    maximo: 3
                    Layout.fillWidth: true
                }
            }
            Linha {
                Layout.fillWidth: true
                spacing: Tema.e3
                Botao {
                    text: "Escolher…"
                    visible: !Tema.celular
                    tipo: "secundario"
                    Layout.alignment: Qt.AlignBottom
                    onClicked: {
                        escolherPasta.currentFolder = Api.url(pasta.texto)
                        escolherPasta.open()
                    }
                }
                Botao {
                    text: "Abrir a pasta"
                    visible: !Tema.celular
                    tipo: "secundario"
                    Layout.alignment: Qt.AlignBottom
                    onClicked: Qt.openUrlExternally(Api.url(secao.b ? secao.b.pasta : ""))
                }
            }
            Nota {
                text: "Também faz um backup ao fechar o Rustinho. Se o computador ficar desligado no horário, faz na próxima vez que abrir."
                font.pixelSize: Tema.letra.apoio.pixelSize
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignBottom
            }
            LinkAcao {
                visible: !!secao.b && pasta.texto !== secao.b.pastaPadrao
                text: "Voltar para a pasta padrão"
                onClicked: pasta.texto = secao.b.pastaPadrao
            }
            LinkAcao {
                id: abrirCopias
                text: "Restaurar uma cópia"
                objectName: "abrirRestauracao"
                onClicked: secao.todas = true
            }
        }
    }

    // ---------------- Restaurar ----------------
    Faixa {
        objectName: "listaRestaurar"
        visible: secao.todas
        titulo: "Cópias disponíveis"
        subtitulo: "voltar os dados para uma data"
        Layout.fillWidth: true
        botaoDoTitulo: Botao {
            id: outroArquivo
            text: "Abrir outro arquivo…"
            tipo: "secundario"
            onClicked: escolherArquivo.open()
        }

        Pilulas {
            nome: "Onde o backup está guardado"
            modelo: [{ id: "computador", nome: "Neste computador" }, { id: "nuvem", nome: "No Google Drive" }]
            atual: secao.onde
            visible: !!secao.b && secao.b.drive
            onEscolhido: id => {
                if (id === "nuvem")
                    secao.buscarNuvem()
                else
                    secao.onde = "computador"
            }
        }

        ColumnLayout {
            visible: secao.conflitoNota !== null
            readonly property string sugestao: secao.conflitoNota ? secao.conflitoNota.sugestao : ""
            Layout.fillWidth: true
            Nota {
                Layout.fillWidth: true
                textFormat: Text.PlainText
                text: secao.conflitoNota ? secao.conflitoNota.aviso : ""
            }
            Botao {
                visible: parent.sugestao !== "copia"
                text: parent.sugestao === "manual" ? "Conferi na SEFAZ e escolho o computador" : "Confirmar o histórico do computador"
                onClicked: secao.escolherHistorico("computador")
            }
            Botao {
                visible: parent.sugestao !== "computador"
                text: parent.sugestao === "manual" ? "Conferi na SEFAZ e escolho a cópia" : "Confirmar o histórico da cópia"
                onClicked: secao.escolherHistorico("copia")
            }
        }
        Nota {
            visible: !secao.conflitoNota && secao.conferencias.length > 0
            Layout.fillWidth: true
            text: "Digite a senha para registrar a conferência e retomar a restauração."
        }
        // Senha diferente (backup antigo ou de outra loja).
        SuperficieCartao {
            visible: secao.pedirSenhaDe !== null && !secao.conflitoNota
            color: Tema.cartaoDestaque
            radius: Tema.raio
            Layout.fillWidth: true
            implicitHeight: linhaSenha.implicitHeight + 2 * Tema.medida.entreNumeros
            Linha {
                id: linhaSenha
                x: Tema.e4; y: Tema.medida.entreNumeros
                width: parent.width - 2 * x
                spacing: Tema.e3
                Selecao {
                    id: gerenteDoReparo
                    objectName: "gerenteDoReparo"
                    visible: secao.gerentesDoReparo.length > 0
                    rotulo: "Seu nome"
                    modelo: secao.gerentesDoReparo.map(g => g.nome)
                    Layout.fillWidth: true
                    Binding {
                        target: gerenteDoReparo.janelaDeEscolha
                        property: "opacity"
                        when: !!Api.consultasSuspensas
                        value: 0
                    }
                }
                Campo {
                    id: senhaOutra
                    rotulo: secao.gerentesDoReparo.length ? "Senha atual do gerente"
                                                         : "Senha de um gerente ou código de recuperação"
                    senha: true
                    podeVer: true
                    maximo: 256
                    Layout.fillWidth: true
                    onConfirmado: secao.restaurar(secao.pedirSenhaDe, senhaOutra.texto)
                }
                Botao {
                    text: secao.conferencias.length ? "Registrar e restaurar" : "Restaurar"
                    tipo: "perigo"
                    Layout.alignment: Qt.AlignBottom
                    onClicked: secao.restaurar(secao.pedirSenhaDe, senhaOutra.texto)
                }
            }
        }

        Nota {
            visible: secao.restaurando
            text: "Restaurando… pode levar alguns segundos."
            color: Tema.azulEscuro
            Layout.fillWidth: true
        }
        Nota {
            readonly property var lista: secao.onde === "nuvem" ? secao.nuvem : (secao.b ? secao.b.lista : [])
            visible: !secao.buscandoNuvem && lista.length === 0
            text: secao.onde === "nuvem" ? "Nenhum backup no Google Drive ainda." : "Nenhum backup nesta pasta ainda."
            Layout.fillWidth: true
        }
        Nota {
            visible: secao.buscandoNuvem
            text: "Buscando no Google Drive…"
            Layout.fillWidth: true
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 0
            CabecalhoLista {
                visible: !Tema.estreito && copias.modelo.length > 0
                Layout.fillWidth: true
                colunasDaLista: [{titulo: "Data da cópia", largura: Tema.medida.linhaDupla * 3},
                                 {titulo: "Caixa"}, {titulo: "Tamanho", largura: Tema.medida.linhaDupla * 2},
                                 {titulo: "Proteção", largura: Tema.medida.linhaDupla * 2},
                                 {titulo: "Ação", largura: Tema.medida.linhaDupla * 2}]
            }
            LinhasDaPagina {
                id: copias
                spacing: 0
                // O primeiro bloco já existe quando a guia mede a linha, mesmo longe da vista.
                porBloco: secao.comGuia ? Math.max(20, secao.indicada + 1) : 20
                Layout.fillWidth: true
                modelo: !secao.todas ? [] : secao.onde === "nuvem" ? secao.nuvem : (secao.b ? secao.b.lista : [])
                delegate: LinhaBase {
                    id: faixaDaLista
                    required property var modelData
                    required property int index
                    ordemDaLinha: (parent?.primeira || 0) + index
                    nomeDaLinha: [dataCopia.text, computador.text, tamanhoCopia.text, protecao.texto].join(", ")
                    recebeTrave: false
                    Layout.fillWidth: true
                    GridLayout {
                        Layout.fillWidth: true
                        columns: Tema.estreito ? 1 : 5
                        columnSpacing: Tema.medida.vaoLinha
                        rowSpacing: Tema.e2
                        ColumnLayout {
                            Layout.preferredWidth: Tema.medida.linhaDupla * 3
                            Layout.fillWidth: Tema.estreito
                            Text {
                                id: dataCopia
                                text: faixaDaLista.modelData.quando
                                textFormat: Text.PlainText
                                color: faixaDaLista.corDoNome
                                font: faixaDaLista.letraDoNome
                                Layout.fillWidth: true
                                wrapMode: Text.Wrap
                            }
                            Chip {
                                texto: faixaDaLista.modelData.antes ? "antes de restaurar" : ""
                                visible: !!texto
                                color: Tema.rosa
                            }
                        }
                        Text {
                            id: computador
                            text: secao.nomeCaixa(faixaDaLista.modelData.caixa)
                            textFormat: Text.PlainText
                            color: faixaDaLista.corDoApoio
                            font: Tema.letra.lista
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }
                        Text {
                            id: tamanhoCopia
                            text: secao.tamanho(faixaDaLista.modelData.tamanho)
                            textFormat: Text.PlainText
                            color: faixaDaLista.corDoTexto
                            font: Tema.letra.lista
                            Layout.preferredWidth: Tema.medida.linhaDupla * 2
                        }
                        RowLayout {
                            Layout.preferredWidth: Tema.medida.linhaDupla * 2
                            Chip {
                                id: protecao
                                texto: faixaDaLista.modelData.temSenha ? "Trancado" : "Sem trancar"
                                funcao: faixaDaLista.modelData.temSenha ? "certo" : "atencao"
                            }
                        }
                        Botao {
                            id: botaoDaCopia
                            text: "Restaurar"
                            tipo: "secundario"
                            Layout.preferredWidth: Tema.medida.linhaDupla * 2
                            // A primeira página pode nascer antes de a seção terminar de ler a lista.
                            Binding {
                                target: secao
                                property: "botaoIndicado"
                                value: botaoDaCopia
                                when: faixaDaLista.ordemDaLinha === secao.indicada
                                restoreMode: Binding.RestoreNone
                            }
                            enabled: !secao.restaurando && !!secao.b && !secao.b.ocupado
                            onClicked: secao.perguntarRestaurar(faixaDaLista.modelData)
                        }
                    }
                }
            }
        }
    }

    Component.onCompleted: carregar()
}
