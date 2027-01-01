import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import rustinho

// Primeira vez que o Rustinho abre neste computador.
FocusScope {
    id: tela
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Boas-vindas"
    // E7-7 (PEND-30 (a), decisão do proprietário de 26/11/2026): com o banco vazio e cópias da loja na pasta de backup
    // deste computador (o Rustinho reinstalado), oferece restaurar antes de criar uma loja nova.
    property var copiasLocais: []
    property var copias: []
    // B7 da R1 da 008: a cópia escolhida (a mais nova; dá para escolher outra se ela não abrir).
    property int escolhida: 0
    // B5 da R2 da 008: sem o Google Drive na Beta, o pen drive é a recuperação de um computador perdido. A pasta
    // escolhida pelo seletor do sistema ("" = a pasta de backup padrão deste computador).
    property string pastaDasCopias: ""

    function procurarEmOutraPasta(url) {
        const pasta = Api.caminho(url.toString())
        const r = Api.chamar("inicio_copias", { pasta: pasta })
        if (!r.ok || !Array.isArray(r.dados) || r.dados.length === 0) {
            ServicosDaTela.avisar("Nenhuma cópia do Rustinho nessa pasta.", "erro")
            return
        }
        reunirCopias(r.dados, pasta)
        painelRestaurar.open()
    }
    function reunirCopias(outras, pasta) {
        // A pasta do pedido precisa ser a do arquivo, mesmo ao voltar à cópia local.
        const caminhos = new Set(copiasLocais.map(c => c.caminho))
        const fora = outras.filter(c => !caminhos.has(c.caminho)).map(c => Object.assign({}, c, {deFora:true}))
        const data = c => c.quando.replace(/^(\d{2})\/(\d{2})\/(\d{4})/, "$3$2$1")
        pastaDasCopias = pasta
        copias = copiasLocais.concat(fora).sort((a,b) => data(b).localeCompare(data(a)))
        escolhida = Math.max(0, copias.findIndex(c => c.caminho === outras[0].caminho))
        lembrar()
    }
    function lembrar() {
        const estado = {loja: loja.texto, caixa: caixa.texto, nome: nome.texto}
        const copia = copias[escolhida]
        // Sem caminhos de mídias removíveis. Só reconhece um arquivo ainda presente.
        if (copia?.nome && !copia.deFora)
            estado.copia = copia.nome
        acesso.guardar(estado)
    }
    Component.onCompleted: {
        const salvo = acesso.ler()
        if (typeof salvo.loja === "string") loja.texto = salvo.loja
        if (typeof salvo.caixa === "string") caixa.texto = salvo.caixa
        if (typeof salvo.nome === "string") nome.texto = salvo.nome
        const r = Api.chamar("inicio_copias", {})
        copiasLocais = r.ok && Array.isArray(r.dados) ? r.dados : []
        copias = copiasLocais
        if (salvo.copia)
            escolhida = Math.max(0, copias.findIndex(c => c.nome === salvo.copia))
    }

    function restaurarCopia() {
        senhaCopia.erro = ""
        const c = copias[escolhida]
        if (!c || !senhaCopia.texto) return
        Api.chamarDemorado("inicio_restaurar", { arquivo: c.caminho, senha: senhaCopia.texto, pasta: c.deFora ? pastaDasCopias : "" }, "Restaurando a loja…", r => {
            if (r.ok) {
                acesso.guardar(null)
                painelRestaurar.close()
                ServicosDaTela.avisar("A loja foi restaurada da cópia de " + c.quando + ". Entre com o seu usuário.", "ok")
                ServicosDaTela.atualizarEstado()
                ServicosDaTela.trocarPara("TelaEntrar")
                return
            }
            senhaCopia.erro = r.erro
            senhaCopia.focarSempre()
        })
    }

    function comecar() {
        for (const c of [loja, caixa, nome, senha, senha2])
            c.erro = ""
        // No registro (no Android, no logcat): o teste do emulador sabe se o
        // cadastro foi pedido e por que foi recusado. Nunca as senhas.
        console.info("Rustinho: cadastro inicial pedido")
        // T009b P3 (parecer 89, M4): criar a loja deriva as chaves (alguns segundos): numa tarefa à parte, com a espera
        // "Conferindo…" na tela, em vez de a janela parar sem sinal de vida.
        Api.chamarDemorado("configurar_inicio", {
            mostraCodigo: true,
            loja: loja.texto,
            caixa: caixa.texto,
            nome: nome.texto,
            senha: senha.texto,
            senha2: senha2.texto
        }, "Conferindo…", tela.depoisDeComecar)
    }

    function depoisDeComecar(r) {
        if (r.ok) {
            acesso.guardar(null)
            ServicosDaTela.entrou(r.dados)
            return
        }
        console.warn("Rustinho: cadastro inicial recusado (" + (r.campo || "geral") + "): " + r.erro)
        const campos = { loja: loja, caixa: caixa, nome: nome, senha: senha, senha2: senha2 }
        const alvo = campos[r.campo]
        if (alvo) {
            alvo.erro = r.erro
            alvo.focarSempre()
        } else {
            ServicosDaTela.avisar(r.erro, "erro")
        }
    }

    MolduraDeAcesso {
        id: acesso
        anchors.fill: parent
        chave: "TelaBoasVindas"
        legenda: "Vamos preparar este " + Tema.aparelho + " para a loja."

        // Quem reinstalou deve ver a cópia antes de começar outra loja.
        ColumnLayout {
            visible: tela.copias.length > 0
            Layout.fillWidth: true
            spacing: Tema.e2
            Nota {
                text: tela.copias.length === 0 ? ""
                      : (tela.pastaDasCopias ? "Encontrei cópias da loja"
                                             : "Encontrei cópias da loja neste " + Tema.aparelho)
                        + ". A mais nova é de " + tela.copias[0].quando
                        + ". Se o Rustinho foi reinstalado, restaure a loja a partir da cópia: ela volta como estava."
                font: Tema.letra.apoio
                Layout.fillWidth: true
            }
            Botao {
                Layout.fillWidth: true
                text: "Restaurar a loja a partir da cópia"
                onClicked: painelRestaurar.open()
            }
        }
        Titulo { text: "A loja"; font: Tema.letra.tituloCartao }
        Linha {
            Layout.fillWidth: true
            spacing: Tema.e4
            Campo {
                id: loja
                onEditado: tela.lembrar()
                rotulo: "Nome da loja"
                dica: "Ex.: Auto Peças Central"
                maximo: 80
                Layout.fillWidth: true
                onConfirmado: caixa.focar()
            }
            Campo {
                id: caixa
                onEditado: tela.lembrar()
                rotulo: "Nome deste " + Tema.aparelho
                texto: Tema.celular ? "Celular 1" : "Caixa 1"
                maximo: 30
                Layout.fillWidth: true
                onConfirmado: nome.focar()
            }
        }
        Linha {
            Layout.fillWidth: true
            spacing: Tema.e2
            Titulo { text: "Seu usuário"; font: Tema.letra.tituloCartao }
            Nota { text: "Depois você cadastra os outros."; font: Tema.letra.apoio; Layout.fillWidth: true }
        }
        Campo {
            id: nome
            onEditado: tela.lembrar()
            rotulo: "Seu nome"
            dica: "Como vai aparecer na tela de entrada"
            maximo: 40
            Layout.fillWidth: true
            onConfirmado: senha.focar()
        }
        Linha {
            spacing: Tema.e4
            Layout.fillWidth: true
            Campo {
                id: senha
                rotulo: "Senha"
                senha: true
                // M-28 (T013; parecer 40, M-2): quem começa a loja é gerente; mínimo 4, e a recomendação de uma
                // senha maior vai na nota abaixo (não cabe no campo).
                dica: "Pelo menos 4 caracteres"
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: senha2.focar()
            }
            Campo {
                id: senha2
                rotulo: "Repita a senha"
                senha: true
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: tela.comecar()
            }
        }
        Nota {
            readonly property bool ehAviso: true
            ProtecaoAviso {}
            objectName: "recomendacaoSenhaGerente"
            text: "Recomendamos uma senha maior, como uma frase curta: ela protege a loja e as cópias de segurança."
            Layout.fillWidth: true
        }
        Botao {
            text: "Começar"
            atalho: "Enter"
            Layout.fillWidth: true
            icone: "direita"
            onClicked: tela.comecar()
        }
        ColumnLayout {
            spacing: 0
            Layout.fillWidth: true
            LinkAcao {
                objectName: "juntarEsteComputador"
                text: "Juntar este " + Tema.aparelho + " a outro caixa da loja"
                Layout.fillWidth: true
                onClicked: ServicosDaTela.trocarPara("TelaJuntar")
            }
            // B5 da R2 da 008: a cópia num pen drive ou noutra pasta (o seletor do sistema).
            LinkAcao {
                objectName: "restaurarDeOutraPasta"
                text: "Restaurar de um pen drive ou outra pasta"
                Layout.fillWidth: true
                onClicked: escolherPastaDasCopias.open()
            }
        }
    }

    StackView.onActivated: loja.focarSempre()

    FolderDialog {
        id: escolherPastaDasCopias
        title: "Onde está a cópia da loja (pen drive ou outra pasta)"
        onAccepted: tela.procurarEmOutraPasta(selectedFolder)
    }

    // PEND-30: a senha de um gerente da loja da cópia (a cópia sai trancada com a chave da loja).
    Painel {
        id: painelRestaurar
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Restaurar a loja"
        contentItem: ColumnLayout {
            spacing: Tema.e3
            Nota {
                text: !tela.copias[tela.escolhida] ? ""
                      : "A loja volta como estava na cópia de " + tela.copias[tela.escolhida].quando
                        + ". Digite a senha de um gerente da loja (a que ele usava quando a cópia foi feita)"
                        + " ou o código de recuperação de um gerente."
                font.pixelSize: Tema.letra.corpo.pixelSize
                Layout.fillWidth: true
            }
            // B7. Se a mais nova não abrir, a lista oferece todas as cópias encontradas.
            Selecao {
                objectName: "copia_" + tela.escolhida
                rotulo: "Cópia da loja"
                Layout.fillWidth: true
                modelo: tela.copias.map(c => c.quando + (c.caixa ? " · " + c.caixa : "")
                                       + (c.deFora ? " · Outra pasta" : ""))
                indice: tela.escolhida
                onEscolhido: {
                    tela.escolhida = indice
                    tela.lembrar()
                    senhaCopia.erro = ""
                    senhaCopia.focarSempre()
                }
            }
            Campo {
                id: senhaCopia
                rotulo: "Senha de um gerente ou código de recuperação"
                senha: true
                podeVer: true
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: tela.restaurarCopia()
            }
            Botao {
                text: "Restaurar"
                enabled: !!tela.copias[tela.escolhida] && !!senhaCopia.texto
                tipo: "principal"
                Layout.alignment: Qt.AlignRight
                onClicked: tela.restaurarCopia()
            }
        }
        onOpened: senhaCopia.focarSempre()
    }
}
