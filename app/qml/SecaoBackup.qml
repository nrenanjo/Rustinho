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
    spacing: 14
    readonly property var janela: ApplicationWindow.window
    property var b: null
    property bool estavaOcupado: false
    property string onde: "computador"      // lista: "computador" ou "nuvem"
    property var nuvem: []
    property bool buscandoNuvem: false
    property bool todas: false
    property var pedirSenhaDe: null         // cópia que pediu outra senha
    property bool restaurando: false
    property bool conectando: false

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
            saiuDeVista = b !== null
        } else if (saiuDeVista) {
            saiuDeVista = false
            // A lista do Google Drive é a de antes, e buscá-la segura a janela (sem internet, por até um minuto): volta a mostrar
            // os deste computador, que estão em dia, e tocar no Google Drive busca de novo.
            onde = "computador"
            carregar()
        }
    }

    function carregar() {
        const r = Api.chamar("backup_ler")
        if (!r.ok) {
            janela.avisar(r.erro, "erro")
            return
        }
        const antes = estavaOcupado
        b = r.dados
        estavaOcupado = b.ocupado
        if (antes && !b.ocupado && conectando) {
            conectando = false
            if (b.drive)
                janela.avisar("Google Drive conectado. O backup mais novo já foi para lá.", "ok")
            else
                janela.avisar("Não deu para conectar: " + (b.situacao.nuvemErro || "o navegador foi fechado antes de permitir."), "erro")
        } else if (antes && !b.ocupado) {
            if (b.situacao.erro)
                janela.avisar("O backup não deu certo: " + b.situacao.erro, "erro")
            else if (b.nuvem && b.situacao.nuvemErro)
                janela.avisar("Backup feito no computador, mas não foi para o Google Drive: " + b.situacao.nuvemErro, "erro")
            else {
                janela.avisar("Backup feito e conferido.", "ok")
                if (onde === "nuvem" && b.nuvem)
                    buscarNuvem(true)
            }
        }
        mostrarAjustes()
    }

    // O "Salvar" daqui: quem mostra esta parte grava (chama salvar) e diz o que falta nas outras.
    signal querSalvar()
    // `depois(salvou)`: opcional, para quem está salvando mais de uma parte.
    function salvar(depois) {
        pasta.erro = ""; hora.erro = ""; dias.erro = ""
        janela.chamarGerente("backup_salvar", { pasta: pasta.texto, hora: hora.texto, dias: dias.texto }, r => {
            if (r.ok) {
                b = r.dados
                mostrarAjustes(true)
                janela.avisar("Ajustes do backup salvos.", "ok")
            } else if (campos[r.campo]) {
                campos[r.campo].erro = r.erro
            }
            // Quem não é gerente e fechou a senha: a recusa é a do gerente. O erro que não é de um campo, quem salva diz.
            depois(r.ok, r.campo === "gerente" || r.campo === "precos", campos[r.campo] ? "" : r.erro)
        })
    }

    function agora() {
        janela.chamarGerente("backup_agora", {}, r => {
            if (!r.ok) {
                janela.avisar(r.erro, "erro")
                return
            }
            estavaOcupado = true
            b = r.dados
            b.ocupado = true
        })
    }

    function conectar() {
        janela.chamarGerente("backup_conectar_drive", {}, r => {
            if (!r.ok) {
                janela.avisar(r.erro, "erro")
                return
            }
            estavaOcupado = true
            conectando = true
            carregar()
        })
    }

    function desligar() {
        janela.confirmar("Parar de mandar para o Google Drive?",
                         "As cópias que já estão lá continuam lá. As novas ficam só neste computador.",
                         "Parar", () => janela.chamarGerente("backup_desligar_drive", {}, r => {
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
                janela.avisar(r.erro, "erro")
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

    function perguntarRestaurar(c) {
        let msg = "Os dados do Rustinho vão voltar para como estavam em " + c.quando + ". "
                + "Antes, o Rustinho guarda uma cópia de agora (fica na lista como \"antes de restaurar\"), então dá para desfazer."
        if (b && b.sincronizacao)
            msg += "\n\nCom a sincronização ligada, este caixa recebe de novo dos outros tudo o que mudou depois dessa data."
        janela.confirmar("Restaurar o backup de " + c.quando + "?", msg, "Continuar", () => {
            // Restaurar sempre pede a senha de um gerente.
            secao.pedirSenhaDe = c
            senhaOutra.texto = ""
            senhaOutra.erro = ""
            senhaOutra.focar()
        }, "perigo")
    }

    // A seta e o Esc das Configurações desistem primeiro da restauração que
    // espera a senha (o botão "Cancelar" saiu na correção definitiva do
    // botão de retorno, 07/11/2026). true = desistiu (fica na tela).
    function aoEsc() {
        if (secao.pedirSenhaDe === null || secao.restaurando)
            return false
        secao.pedirSenhaDe = null
        senhaOutra.texto = ""
        senhaOutra.erro = ""
        return true
    }

    function restaurar(c, senhaDigitada) {
        restaurando = true
        esperaRestaurar.copia = c
        esperaRestaurar.senhaUsada = senhaDigitada
        esperaRestaurar.start()
    }

    Timer {
        id: esperaRestaurar
        property var copia: null
        property string senhaUsada: ""
        interval: 120
        onTriggered: {
            const c = esperaRestaurar.copia
            // Demorada (baixar do Drive, conferir, restaurar): roda à parte,
            // com a tela de espera (0.9.15).
            janela.chamarGerenteDemorado("backup_restaurar", { arquivo: c.nuvem ? c.nome : c.caminho, nuvem: !!c.nuvem,
                                                               senha: esperaRestaurar.senhaUsada }, "Restaurando o backup…", r => {
                secao.restaurando = false
                if (r.ok) {
                    secao.pedirSenhaDe = null
                    // A3: saindo do modo seguro, o banco restaurado é
                    // conferido de novo ao abrir; até lá nada é gravado.
                    if (r.dados && r.dados.reabrir)
                        janela.avisar("Backup de " + c.quando + " restaurado" + (r.dados.conferido ? " e conferido" : "") + ". Feche e abra o Rustinho para voltar a usar este caixa.", "ok")
                    else
                        janela.avisar("Backup de " + c.quando + " restaurado. Entre de novo.", "ok")
                    janela.atualizarEstado()
                    janela.trocarPara("TelaEntrar")
                    return
                }
                if (r.campo === "senha") {
                    secao.pedirSenhaDe = c
                    senhaOutra.erro = esperaRestaurar.senhaUsada !== "" ? r.erro : ""
                    senhaOutra.focar()
                    return
                }
                janela.avisar(r.erro, "erro")
                secao.carregar()
            })
        }
    }

    Timer {
        interval: 1500
        repeat: true
        running: !!secao.b && secao.b.ocupado && secao.visible
        onTriggered: secao.carregar()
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
            spacing: 12
            Botao {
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
        readonly property bool ehAviso: true
        ProtecaoAviso { parent: situacaoBackup; visible: parent.comErro || !!(secao.b && secao.b.nuvem && (secao.b.situacao.nuvemErro || (secao.b.protecao && secao.b.protecao.nivel === 'critico'))) }
        readonly property bool comErro: !!secao.b && secao.b.situacao.erro !== ""
        color: comErro ? Tema.cartaoDestaque : Tema.cartao
        Layout.fillWidth: true
        Linha {
            spacing: 18
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 6
                Layout.fillWidth: true
                Text {
                    text: !secao.b ? "" : secao.b.situacao.ultimo
                          ? "Último backup " + secao.quando(secao.b.situacao.ultimo)
                          : "Ainda não teve nenhum backup"
                    textFormat: Text.PlainText
                    color: Tema.tinta
                    font.family: Tema.titulo
                    font.weight: Font.Bold
                    font.pixelSize: Tema.estreito ? 24 : 28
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
                        { ok: secao.b.drive && secao.b.situacao.nuvemErro === "" && secao.b.situacao.nuvemUltimo !== "",
                          ruim: secao.b.nuvem && secao.b.situacao.nuvemErro !== "",
                          texto: !secao.b.driveNaVersao ? "No Google Drive: volta na versão 0.9.20"
                                 : !secao.b.nuvem ? "No Google Drive: desligado"
                                 : secao.b.situacao.nuvemErro !== "" ? "No Google Drive: " + secao.b.situacao.nuvemErro
                                 : secao.b.situacao.nuvemUltimo ? "No Google Drive: enviado " + secao.quando(secao.b.situacao.nuvemUltimo)
                                 : "No Google Drive: esperando o primeiro envio" }
                    ].concat(!secao.b.nuvem || !secao.b.protecao ? [] : [
                        // E7-4 (P-10, decisão do proprietário de 26/11/2026): nunca "em dia" sem a prova do Google Drive.
                        { ok: secao.b.protecao.nivel === "em_dia",
                          ruim: secao.b.protecao.nivel === "critico",
                          texto: secao.b.protecao.nivel === "em_dia"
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
                        spacing: 8
                        Layout.fillWidth: true
                        Rectangle {
                            width: 10; height: 10; radius: 5
                            color: modelData.ruim ? Tema.vermelho : modelData.ok ? Tema.verdeEscuro : Tema.apagado
                            Layout.alignment: Qt.AlignTop
                            Layout.topMargin: 6
                        }
                        Text {
                            text: modelData.texto
                            textFormat: Text.PlainText
                            color: modelData.ruim ? Tema.vermelho : Tema.tinta
                            font.family: Tema.texto
                            font.pixelSize: 15
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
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

    // ---------------- Proteção ----------------
    Faixa {
        id: protecaoBackup
        readonly property bool ehAviso: true
        ProtecaoAviso { parent: protecaoBackup.notaDoSubtitulo; visible: !!secao.b && !secao.b.temSenha }
        titulo: "Proteção"
        subtitulo: secao.b && secao.b.temSenha ? "trancado · abre com a senha de um gerente" : "ainda sem trancar"
        color: secao.b && !secao.b.temSenha ? Tema.cartaoDestaque : Tema.cartao
        Layout.fillWidth: true
        Nota {
            readonly property bool ehAviso: true
            ProtecaoAviso { visible: !!secao.b && !secao.b.temSenha }
            text: secao.b && secao.b.temSenha
                  ? "Os backups saem trancados. Para restaurar (aqui ou num computador novo), é pedida a senha de um gerente: a de agora ou a de quando o backup foi feito."
                  : "Os backups ficam trancados assim que um gerente entrar no Rustinho. Até lá, ficam só neste computador."
            Layout.fillWidth: true
        }
        Text {
            readonly property bool ehAviso: true
            ProtecaoAviso {}
            text: "A proteção é a senha do gerente: com uma senha curta, quem copiar os dados descobre testando. Para proteger de verdade, o gerente deve usar 12 ou mais caracteres, de preferência uma frase. Sem nenhuma senha de gerente, o backup não abre — nem o Rustinho consegue."
            color: Tema.vermelho
            font.family: Tema.texto
            font.weight: Font.DemiBold
            font.pixelSize: 14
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
        readonly property bool ehAviso: true
        ProtecaoAviso { parent: faixaDrive.notaDoSubtitulo; visible: !!secao.b && !secao.b.driveNaVersao }
        subtitulo: !secao.b ? "" : !secao.b.driveNaVersao ? "volta na versão 0.9.20"
                   : secao.b.drive ? "conectado · pasta “Rustinho Backup”" : "cópia fora da loja, de graça"
        corTitulo: Tema.azulEscuro
        Layout.fillWidth: true

        // 0. DRV-BETA (decisão do proprietário de 27/11/2026): a 0.9.19 Beta sai sem o Google Drive.
        Nota {
            readonly property bool ehAviso: true
            ProtecaoAviso {}
            objectName: "driveForaDaVersao"
            visible: !!secao.b && !secao.b.driveNaVersao
            text: "O Google Drive volta na versão 0.9.20. As cópias continuam neste computador e no pen drive."
            Layout.fillWidth: true
        }

        // 1. Falta o rclone.
        ColumnLayout {
            visible: !!secao.b && secao.b.driveNaVersao && !secao.b.rclone
            spacing: 10
            Layout.fillWidth: true
            Nota {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                text: Qt.platform.os === "windows"
                      ? "Falta o programa que leva os arquivos até o Drive. Ele vem com o instalador: instale o Rustinho de novo (os dados ficam)."
                      : "Falta um programa grátis que leva os arquivos até o Drive. Abra o terminal, cole a linha abaixo e digite a sua senha do computador:"
                Layout.fillWidth: true
            }
            RowLayout {
                visible: Qt.platform.os !== "windows"
                spacing: 10
                Rectangle {
                    color: Tema.papel
                    radius: Tema.raioCampo
                    implicitWidth: comando.implicitWidth + 28
                    implicitHeight: comando.implicitHeight + 16
                    TextEdit {
                        id: comando
                        anchors.centerIn: parent
                        text: "sudo pacman -S rclone"
                        readOnly: true
                        selectByMouse: true
                        color: Tema.tinta
                        font.family: "monospace"
                        font.pixelSize: 16
                    }
                }
                Botao {
                    text: "Copiar"
                    tipo: "secundario"
                    onClicked: {
                        comando.selectAll()
                        comando.copy()
                        comando.deselect()
                        secao.janela.avisar("Copiado.", "ok")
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
            spacing: 10
            Layout.fillWidth: true
            Nota {
                text: "Clique em conectar: o navegador abre, você entra na sua conta do Google e clica em \"Permitir\". "
                      + "O Rustinho não vê a sua senha do Google e só enxerga os arquivos que ele mesmo mandar."
                Layout.fillWidth: true
            }
            RowLayout {
                spacing: 12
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
                    font.pixelSize: 14
                }
            }
        }

        // 3a. Conectado, mas a conexão venceu (A2 da R1 da 008; 12.1-c (a): só o gerente reconecta).
        ColumnLayout {
            visible: !!secao.b && secao.b.drive && !!secao.b.reconectar
            spacing: 10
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
        RowLayout {
            visible: !!secao.b && secao.b.drive
            spacing: 12
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 6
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

    // ---------------- Onde e quando ----------------
    Faixa {
        titulo: "Onde e quando"
        subtitulo: Tema.celular ? "neste aparelho" : "neste computador"
        Layout.fillWidth: true
        Linha {
            spacing: 12
            Layout.fillWidth: true
            Campo {
                id: pasta
                rotulo: "Pasta dos backups"
                maximo: 500
                Layout.fillWidth: true
            }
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
                text: "Abrir"
                visible: !Tema.celular
                tipo: "secundario"
                Layout.alignment: Qt.AlignBottom
                onClicked: Qt.openUrlExternally(Api.url(secao.b ? secao.b.pasta : ""))
            }
        }
        Linha {
            spacing: 12
            Layout.fillWidth: true
            Campo {
                id: hora
                rotulo: "Horário do backup"
                dica: "18:00"
                maximo: 5
                Layout.preferredWidth: 170
            }
            Campo {
                id: dias
                rotulo: "Guardar"
                sufixo: "dias"
                numerico: true
                maximo: 3
                Layout.preferredWidth: 140
            }
            Nota {
                text: "Também faz um backup ao fechar o Rustinho. Se o computador ficar desligado no horário, faz na próxima vez que abrir."
                font.pixelSize: 14
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignBottom
            }
            Botao {
                text: "Salvar"
                tipo: "secundario"
                icone: "check"
                Layout.alignment: Qt.AlignBottom
                onClicked: secao.querSalvar()
            }
        }
        Nota {
            visible: !!secao.b && pasta.texto !== secao.b.pastaPadrao
            text: "<a href='#'>Voltar para a pasta padrão</a>"
            textFormat: Text.StyledText
            linkColor: Tema.azulEscuro
            font.pixelSize: 14
            onLinkActivated: pasta.texto = secao.b.pastaPadrao
            MouseArea { anchors.fill: parent; acceptedButtons: Qt.NoButton; cursorShape: Qt.PointingHandCursor }
        }
    }

    // ---------------- Restaurar ----------------
    Faixa {
        titulo: "Restaurar"
        subtitulo: "voltar os dados para uma data"
        Layout.fillWidth: true

        RowLayout {
            spacing: 12
            Layout.fillWidth: true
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
            Item { Layout.fillWidth: true }
            Botao {
                text: "Abrir outro arquivo…"
                tipo: "secundario"
                onClicked: escolherArquivo.open()
            }
        }

        // Senha diferente (backup antigo ou de outra loja).
        SuperficieCartao {
            visible: secao.pedirSenhaDe !== null
            color: Tema.cartaoDestaque
            radius: Tema.raio
            Layout.fillWidth: true
            implicitHeight: linhaSenha.implicitHeight + 28
            Linha {
                id: linhaSenha
                x: 16; y: 14
                width: parent.width - 32
                spacing: 12
                Campo {
                    id: senhaOutra
                    rotulo: "Senha de um gerente (backup de antes da 0.9.11: a senha do backup)"
                    senha: true
                    maximo: 256
                    Layout.fillWidth: true
                    onConfirmado: secao.restaurar(secao.pedirSenhaDe, senhaOutra.texto)
                }
                Botao {
                    text: "Restaurar"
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

        LinhasDaPagina {
            spacing: secao.spacing
            Layout.fillWidth: true
            modelo: {
                const lista = secao.onde === "nuvem" ? secao.nuvem : (secao.b ? secao.b.lista : [])
                return secao.todas ? lista : lista.slice(0, 6)
            }
            delegate: Rectangle {
                id: faixaDaLista
                required property var modelData
                required property int index
                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                readonly property bool par: (index + 1) % 2 === 0
                color: Tema.faixa(faixaDaLista.par, Tema.papel, "transparent")
                palette.window: Tema.superficie(color)
                radius: Tema.raioCampo
                Layout.fillWidth: true
                implicitHeight: 48
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 16
                    anchors.rightMargin: 8
                    spacing: 12
                    Text {
                        text: modelData.quando
                        textFormat: Text.PlainText
                        color: Tema.tintaDaFaixa(faixaDaLista.par)
                        font.family: Tema.texto
                        font.weight: Font.DemiBold
                        font.pixelSize: 16
                        Layout.preferredWidth: 150
                    }
                    Chip {
                        texto: modelData.antes ? "antes de restaurar" : ""
                        color: Tema.rosa
                    }
                    Text {
                        text: secao.nomeCaixa(modelData.caixa) + " · " + secao.tamanho(modelData.tamanho) + (modelData.temSenha ? " · trancado" : " · sem trancar")
                        textFormat: Text.PlainText
                        color: Tema.tintaSuaveDaFaixa(faixaDaLista.par)
                        font.family: Tema.texto
                        font.pixelSize: 15
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }
                    Botao {
                        text: "Restaurar"
                        tipo: "secundario"
                        enabled: !secao.restaurando && !!secao.b && !secao.b.ocupado
                        onClicked: secao.perguntarRestaurar(modelData)
                    }
                }
            }
        }
        Nota {
            readonly property var lista: secao.onde === "nuvem" ? secao.nuvem : (secao.b ? secao.b.lista : [])
            visible: !secao.todas && lista.length > 6
            text: "<a href='#'>Mostrar todos (" + lista.length + ")</a>"
            textFormat: Text.StyledText
            linkColor: Tema.azulEscuro
            font.pixelSize: 14
            onLinkActivated: secao.todas = true
            MouseArea { anchors.fill: parent; acceptedButtons: Qt.NoButton; cursorShape: Qt.PointingHandCursor }
        }
    }

    Component.onCompleted: carregar()
}
