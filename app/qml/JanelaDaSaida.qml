import QtQuick
import QtQuick.Layouts
import rustinho

// 017 (T011; desenho v2 §1.1): "Deixar de ser gerente" e "Sair da loja", numa janelinha só, em até dois passos: quem vai
// cuidar da loja, quando a saída depende disso, e a confirmação, com a senha de quem sai. É uma ação só: até o último
// botão, nada muda.
// Quem calcula é o núcleo (`conta_saida_previa`). As senhas ficam só nos campos, e os campos se esvaziam ao fechar.
Painel {
    id: saida
    objectName: "janelaDaSaida"
    // Guarda o que está preenchido nas telas antes de mandar. Devolve true se guardou; senão, já perguntou, e chama a
    // função recebida se a pessoa quiser continuar.
    property var guardarAntes: null
    // `foiDaLoja`: saiu da loja (a sessão acabou); senão, continua como operador.
    signal saiu(bool foiDaLoja, string texto)
    signal irParaUsuarios(var propriedades)

    // Como o núcleo chama as duas: "deixar_de_ser_gerente" e "sair_da_loja".
    property string tipo: ""
    readonly property bool daLoja: tipo === "sair_da_loja"
    property var previa: null
    property int passo: 0
    property bool enviando: false
    property string erroGeral: ""
    // As permissões que já ficaram com outro gerente nesta abertura: "5 permissões ficaram com Bia."
    property string jaDeixadas: ""
    // Uma chave por abertura: o toque duplo e a nova tentativa são a mesma operação.
    property string chave: ""
    property string chaveDasPermissoes: ""

    readonly property bool dependeDeQuem: !!previa && (previa.ultimoGerente || !!previa.esperando)
    readonly property bool podeEscolher: dependeDeQuem && !previa.textoSemEscolha
    readonly property var pessoa: podeEscolher && quem.indice >= 0 ? previa.candidatos[quem.indice] || null : null
    readonly property bool pessoaSemSenha: !!pessoa && !pessoa.temSenha
    // Com a outra conta, a pessoa já saiu da loja: com esta, só dá para sair também.
    readonly property bool soSair: !!previa && !daLoja && !!previa.textoSoSairDaLoja
    readonly property int permissoes: previa && daLoja && !dependeDeQuem && previa.gerentes.length > 0 ? previa.permissoesParaDeixar : 0

    titulo: daLoja ? "Sair da loja" : "Deixar de ser gerente"
    width: Math.min(Tema.medida.janelinha, Tema.largura - 24)
    voltarUmPasso: () => {
        if (enviando)
            return true
        if (passo === 0 || !dependeDeQuem)
            return false
        mostrarPasso(0)
        return true
    }
    onClosed: {
        // Fechada pela troca de tela com o pedido ainda rodando: a espera passa a ser a da janela.
        if (enviando)
            Api.esperarNaJanela(comando, espera.texto)
        limparSenhas()
    }
    readonly property string comando: daLoja ? "conta_sair_da_loja" : "conta_deixar_de_ser_gerente"

    // `qual` vazio: escolher agora quem vai cuidar da loja, para a saída que já está esperando.
    function abrir(qual) {
        if (opened || enviando)
            return
        const r = Api.chamar("conta_saida_previa")
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        const pedida = r.dados ? r.dados.esperando || qual : ""
        if (!pedida) {
            ServicosDaTela.atualizarEstado()
            ServicosDaTela.avisar(r.dados ? "Sua saída não está mais esperando." : "Sua conta não é mais de gerente.", "info")
            return
        }
        tipo = pedida
        jaDeixadas = ""
        chave = Api.novaChave()
        chaveDasPermissoes = Api.novaChave()
        limparSenhas()
        limparErros()
        mostrarPrevia(r.dados, "")
        deixarCom.indice = 0
        open()
        mostrarPasso(dependeDeQuem ? 0 : 1)
    }
    // `escolhida`: a pessoa que continua escolhida, se ainda puder. Uma só para escolher já vem escolhida.
    function mostrarPrevia(dados, escolhida) {
        previa = dados
        quem.indice = dados.candidatos.length === 1 ? 0 : dados.candidatos.findIndex(c => c.id === escolhida)
    }
    function mostrarPasso(qual) {
        passo = qual
        if (passo === 0 && podeEscolher)
            quem.combo.forceActiveFocus()
        else if (passo === 0 && irAUsuarios.visible)
            irAUsuarios.forceActiveFocus()
        else if (passo === 1 && !soSair)
            senha.focar()
        else
            focarNaSeta()
    }
    // O cursor chega ao campo antes de a janelinha se arrumar (ao abrir, ao mudar de passo, com um erro novo). Faltando
    // altura, o campo inteiro, com o erro dele, fica à vista.
    function mostrarCursor() {
        for (const c of [senhaDela, novaDela, novaDela2, senha, operador, operador2]) {
            if (!c.entrada.activeFocus)
                continue
            const y = c.mapToItem(miolo.contentItem, 0, 0).y
            if (y + c.height > miolo.contentY + miolo.height)
                miolo.contentY = Math.min(miolo.contentHeight - miolo.height, y + c.height + 8 - miolo.height)
        }
    }
    function limparSenhas() {
        for (const c of [senhaDela, novaDela, novaDela2, senha, operador, operador2])
            c.texto = ""
    }
    function limparErros() {
        erroGeral = ""
        for (const c of [quem, senhaDela, novaDela, novaDela2, deixarCom, senha, operador, operador2])
            c.erro = ""
    }
    function falta(campo, texto) {
        campo.erro = texto
        if (campo === quem)
            quem.combo.forceActiveFocus()
        else
            campo.focar()
        return false
    }
    function iguais(nova, repetida) {
        if (nova.texto === repetida.texto)
            return true
        repetida.texto = ""
        return falta(repetida, "As duas senhas não são iguais.")
    }

    function continuar() {
        limparErros()
        if (!pessoa)
            return falta(quem, "Escolha quem vai cuidar da loja.")
        if (pessoaSemSenha)
            return false
        if (senhaDela.texto === "")
            return falta(senhaDela, "Falta a senha que " + pessoa.nome + " usa hoje.")
        if (novaDela.texto === "")
            return falta(novaDela, "Falta a senha de gerente de " + pessoa.nome + ".")
        if (!iguais(novaDela, novaDela2))
            return false
        mostrarPasso(1)
        return true
    }
    function confirmar() {
        if (enviando || passo !== 1 || soSair)
            return
        limparErros()
        if (senha.texto === "") {
            falta(senha, "Digite a sua senha de gerente.")
            return
        }
        if (!daLoja && operador.texto === "") {
            falta(operador, "Crie a sua senha de operador.")
            return
        }
        if (!daLoja && !iguais(operador, operador2))
            return
        if (typeof guardarAntes !== "function" || guardarAntes(() => saida.mandar()))
            mandar()
    }
    function mandar() {
        if (enviando || !opened || passo !== 1)
            return
        enviando = true
        if (permissoes > 0 && deixarCom.indice > 0 && jaDeixadas === "")
            mandarPermissoes(previa.gerentes[deixarCom.indice - 1], permissoes)
        else
            mandarSaida()
    }
    function mandarPermissoes(gerente, quantas) {
        Api.gravarDemorado("vagas_passar", { para: gerente.conta, quantas: quantas, senha: senha.texto }, espera.texto, r => {
            if (!r.ok) {
                naoDeu(r)
                return
            }
            feitoNela = true
            jaDeixadas = quantas === 1 ? "1 permissão de criar gerentes ficou com " + gerente.nome + "."
                                       : quantas + " permissões de criar gerentes ficaram com " + gerente.nome + "."
            // A tela mudou no meio: a saída não foi pedida, e as senhas já não estão aqui.
            if (opened)
                mandarSaida()
            else
                enviando = false
        }, chaveDasPermissoes, true)
    }
    function mandarSaida() {
        const dados = { senha: senha.texto }
        if (pessoa)
            dados.quemCuida = { usuario: pessoa.id, senha: senhaDela.texto, senhaNova: novaDela.texto, senhaNova2: novaDela2.texto }
        const foiDaLoja = daLoja
        const depois = r => {
            if (!r.ok) {
                naoDeu(r)
                return
            }
            enviando = false
            close()
            saiu(foiDaLoja, r.dados && r.dados.texto ? r.dados.texto : "")
        }
        if (foiDaLoja) {
            Api.gravarDemorado("conta_sair_da_loja", dados, espera.texto, depois, chave, true)
            return
        }
        dados.senhaOperador = operador.texto
        dados.senhaOperador2 = operador2.texto
        Api.gravarDemorado("conta_deixar_de_ser_gerente", dados, espera.texto, depois, chave, true)
    }
    // O motivo aparece no campo dele, no passo dele. Só a senha recusada sai; o resto fica como estava.
    function naoDeu(r) {
        enviando = false
        if (!opened) {
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        // A sessão acabou: o programa já está voltando para a entrada, com o motivo.
        if (r.campo === "sessao") {
            close()
            return
        }
        const daPessoa = { quemCuidaSenha: [senhaDela], quemCuidaSenhaNova: [novaDela, novaDela2], quemCuidaSenhaNova2: [novaDela2] }
        const meus = { senha: [senha], senhaOperador: [operador, operador2], senhaOperador2: [operador2] }
        const senhas = (dependeDeQuem ? daPessoa[r.campo] : undefined) || meus[r.campo]
        if (senhas) {
            mostrarPasso(daPessoa[r.campo] ? 0 : 1)
            senhas.forEach(c => c.texto = "")
            falta(senhas[0], r.erro)
        } else if (r.campo === "quemCuida") {
            relerQuemCuida(r.erro)
        } else if (r.campo === "para" || r.campo === "quantas") {
            deixarCom.erro = r.erro
            deixarCom.combo.forceActiveFocus()
        } else {
            erroGeral = r.erro
        }
    }
    // A loja mudou com a janelinha aberta (o outro gerente saiu, ou a pessoa escolhida foi desativada): lê de novo.
    function relerQuemCuida(motivo) {
        const escolhida = pessoa ? pessoa.id : ""
        const r = Api.chamar("conta_saida_previa")
        if (r.ok && r.dados)
            mostrarPrevia(r.dados, escolhida)
        if (!dependeDeQuem) {
            erroGeral = motivo
            return
        }
        mostrarPasso(0)
        if (podeEscolher && motivo !== previa.texto)
            falta(quem, motivo)
    }

    contentItem: ColumnLayout {
        spacing: 18
        MioloDaJanelinha {
            id: miolo
            enabled: !saida.enviando
            onHeightChanged: saida.mostrarCursor()
            onContentHeightChanged: saida.mostrarCursor()

            // ---- Quem vai cuidar da loja ----
            Text {
                objectName: "textoDaSaida"
                visible: saida.passo === 0 && text !== ""
                text: saida.previa ? saida.previa.texto : ""
                textFormat: Text.PlainText
                color: Tema.tinta
                font: Tema.letra.corpo
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Text {
                objectName: "porQueNaoEscolhe"
                visible: saida.passo === 0 && text !== "" && text !== saida.previa.texto
                text: saida.previa ? saida.previa.textoSemEscolha : ""
                textFormat: Text.PlainText
                color: Tema.tinta
                font: Tema.letra.corpo
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Selecao {
                id: quem
                objectName: "quemVaiCuidar"
                visible: saida.passo === 0 && saida.podeEscolher
                rotulo: "Quem vai cuidar da loja"
                modelo: saida.previa ? saida.previa.candidatos.map(c => c.nome) : []
                Layout.fillWidth: true
                // A senha é de cada um: outra pessoa começa com os campos vazios.
                onEscolhido: {
                    for (const c of [senhaDela, novaDela, novaDela2]) {
                        c.texto = ""
                        c.erro = ""
                    }
                }
            }
            Nota {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                objectName: "pessoaSemSenha"
                visible: saida.passo === 0 && saida.pessoaSemSenha
                text: saida.previa ? saida.previa.textoSemSenha : ""
                Layout.fillWidth: true
            }
            Nota {
                visible: senhaDela.visible
                text: saida.pessoa ? "Agora é com " + saida.pessoa.nome + ": confirme com a senha de hoje e crie a senha de gerente." : ""
                Layout.fillWidth: true
            }
            Campo {
                id: senhaDela
                objectName: "senhaDeQuemCuida"
                visible: saida.passo === 0 && !!saida.pessoa && !saida.pessoaSemSenha
                rotulo: saida.pessoa ? "Senha que " + saida.pessoa.nome + " usa hoje" : ""
                tituloInteiro: true
                senha: true
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: novaDela.focar()
            }
            Campo {
                id: novaDela
                objectName: "senhaNovaDeQuemCuida"
                visible: senhaDela.visible
                rotulo: "Senha de gerente, nova"
                dica: "Pelo menos 4 caracteres"
                senha: true
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: novaDela2.focar()
            }
            Campo {
                id: novaDela2
                objectName: "senhaNovaDeQuemCuida2"
                visible: senhaDela.visible
                rotulo: "Repita a senha de gerente"
                senha: true
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: saida.continuar()
            }

            // ---- A confirmação de quem sai ----
            Text {
                objectName: "textoDaConfirmacao"
                visible: saida.passo === 1
                text: saida.soSair ? saida.previa.textoSoSairDaLoja
                      : saida.daLoja ? "Sua conta deixa de entrar neste e nos outros computadores da loja. Suas vendas e registros ficam guardados."
                      : "Você continua trabalhando na loja como operador. Para isso, crie agora a sua senha de operador."
                textFormat: Text.PlainText
                color: Tema.tinta
                font: Tema.letra.corpo
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Text {
                objectName: "quemFicaCuidando"
                visible: saida.passo === 1 && !!saida.pessoa
                text: saida.pessoa ? "Quem vai cuidar da loja: " + saida.pessoa.nome + "." : ""
                textFormat: Text.PlainText
                color: Tema.tinta
                font.family: Tema.texto
                font.weight: Font.DemiBold
                font.pixelSize: 16
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Nota {
                objectName: "textoDosRascunhos"
                visible: saida.passo === 1 && saida.daLoja
                text: saida.previa ? saida.previa.textoRascunhos : ""
                Layout.fillWidth: true
            }
            Nota {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                objectName: "textoOutraConta"
                visible: saida.passo === 1 && !saida.soSair && text !== ""
                text: saida.previa ? saida.previa.textoOutraConta : ""
                Layout.fillWidth: true
            }
            Nota {
                visible: deixarCom.visible
                text: "Antes de sair, você pode deixar para outro gerente as permissões de criar gerentes que você ainda tem."
                Layout.fillWidth: true
            }
            Selecao {
                id: deixarCom
                objectName: "deixarPermissoesCom"
                visible: saida.passo === 1 && saida.permissoes > 0 && saida.jaDeixadas === ""
                rotulo: saida.permissoes === 1 ? "Deixar 1 permissão com" : "Deixar " + saida.permissoes + " permissões com"
                modelo: ["Ninguém"].concat(saida.previa ? saida.previa.gerentes.map(g => g.nome) : [])
                Layout.fillWidth: true
            }
            Nota {
                objectName: "permissoesDeixadas"
                visible: saida.passo === 1 && saida.jaDeixadas !== ""
                text: saida.jaDeixadas
                Layout.fillWidth: true
            }
            Campo {
                id: senha
                objectName: "senhaDeQuemSai"
                visible: saida.passo === 1 && !saida.soSair
                rotulo: "Sua senha de gerente"
                senha: true
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: {
                    if (saida.daLoja)
                        saida.confirmar()
                    else
                        operador.focar()
                }
            }
            Campo {
                id: operador
                objectName: "senhaDeOperadorNova"
                visible: senha.visible && !saida.daLoja
                rotulo: "Senha de operador, nova"
                dica: "Pelo menos 4 caracteres"
                senha: true
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: operador2.focar()
            }
            Campo {
                id: operador2
                objectName: "senhaDeOperadorNova2"
                visible: operador.visible
                rotulo: "Repita a senha de operador"
                senha: true
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: saida.confirmar()
            }
        }
        TextoErro {
            objectName: "erroDaSaida"
            text: saida.erroGeral
        }
        Progresso {
            id: espera
            objectName: "esperaDaSaida"
            visible: saida.enviando
            texto: "Conferindo a senha… pode levar alguns segundos."
            Layout.fillWidth: true
        }
        Flow {
            visible: !saida.enviando
            spacing: 10
            layoutDirection: Qt.RightToLeft
            Layout.fillWidth: true
            Botao {
                id: irAUsuarios
                objectName: "irAUsuarios"
                readonly property bool semGente: !!saida.previa && saida.previa.escolhasRestantes > 0
                visible: saida.passo === 0 && saida.dependeDeQuem
                         && (saida.podeEscolher ? saida.pessoaSemSenha : !saida.previa.lojaCheia)
                text: saida.pessoaSemSenha ? "Definir a senha" : semGente ? "Cadastrar pessoa" : "Abrir Usuários"
                width: Math.min(implicitWidth, parent.width)
                onClicked: {
                    const destino = saida.pessoaSemSenha ? { pessoaParaAbrir: saida.pessoa.id } : { comecarNovo: semGente }
                    saida.close()
                    saida.irParaUsuarios(destino)
                }
            }
            Botao {
                objectName: "continuarSaida"
                visible: saida.passo === 0 && saida.podeEscolher && !saida.pessoaSemSenha
                text: "Continuar"
                width: Math.min(implicitWidth, parent.width)
                onClicked: saida.continuar()
            }
            Botao {
                objectName: "confirmarSaida"
                visible: saida.passo === 1 && !saida.soSair
                text: saida.titulo
                tipo: "perigoSuave"
                width: Math.min(implicitWidth, parent.width)
                onClicked: saida.confirmar()
            }
            Botao {
                objectName: "preferirSairDaLoja"
                visible: saida.passo === 1 && saida.soSair
                text: "Sair da loja"
                tipo: "secundario"
                width: Math.min(implicitWidth, parent.width)
                onClicked: {
                    saida.tipo = "sair_da_loja"
                    saida.mostrarPasso(saida.dependeDeQuem ? 0 : 1)
                }
            }
        }
    }
}
