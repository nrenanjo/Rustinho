import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Usuários da loja e ações autorizadas pelo gerente.
FocusScope {
    id: tela
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Usuários"
    // Se um gerente liberou esta tela para um caixa, acaba ao sair dela.
    Component.onDestruction: Api.chamar("gerente_encerrar", { acoes: ["usuarios"] })
    property var usuarios: []
    readonly property bool gerenteUnico: !soSair && usuarios.filter(u => u.contasDeGerente > 0).length === 1
    Timer {
        running: tela.visible && tela.gerenteUnico && ServicosDaTela.abismoServe
        repeat: true
        triggeredOnStart: true
        interval: 45 * 60 * 1000
        onRunningChanged: if (!running) ServicosDaTela.retirarAviso("segundoGerente")
        onTriggered: ServicosDaTela.avisar(segundoGerente.text, "acao", {
            assunto:"segundoGerente", autor:tela, botao:"Tornar alguém gerente",
            acao:() => {
                if (Tema.estreito) tela.mostrarFicha = false
                lista.forceActiveFocus()
            }
        })
    }
    // Decisão 1 do proprietário (25/11/2026): quem não é gerente abre esta tela sem a senha, mas só vê o "Sair"
    // (trocar de pessoa no caixa não depende do gerente). O resto continua pedindo a senha.
    property bool soSair: false
    property var editando: null      // usuário aberto à direita (null = novo)
    // 017 (T011): a janelinha da saída leva aqui para cadastrar quem vai cuidar da loja, ou para definir a senha de alguém.
    property bool comecarNovo: false
    property string pessoaParaAbrir: ""
    // Celular: a lista e a ficha aparecem uma de cada vez.
    property bool mostrarFicha: false
    // Com o vão dos avisos aberto, a tela fica mais baixa e se parte nesta altura. Sem ele, 0.
    readonly property real corte: ServicosDaTela.abismoServe && height < Tema.altura - 1 ? ServicosDaTela.corteDosAvisos : 0

    Binding on opacity { when: !tela.soSair && !!Api.consultasSuspensas; value: 0 }
    ConferirConsulta {
        proteger: [retirada, juncao, assistencia, saidaCadastro, blocoRetirada.escolhaDoGerente, senhaJuncao.escolhaDoGerente,
                   escolha.janelaDeEscolha, cargo.janelaDeEscolha, taxa.janelaDeEscolha]
        interval: 750
        running: tela.visible && !tela.soSair
        onConferir: {
            if (!ServicosDaTela.disponivel || ServicosDaTela.podeGerente("usuarios", true, true)) return
            if (tela.alterado) tela.guardarRascunhoAgora()
            tela.soSair = true
            saidaCadastro.close()
            for (const campo of [escolha, cargo, taxa])
                campo.limparEscolha()
            retirada.close()
            juncao.close()
            assistencia.close()
            retirada.alvo = null
            retirada.resultado = null
            tela.usuarios = []
            tela.novo()
            tela.mostrarFicha = false
        }
    }

    property bool rascunhoFalhou: false
    property string estadoDaCopia: ""
    property var copia: null
    property bool minhaConta: false
    property bool lendo: true
    property bool gravando: false
    readonly property bool temSenha: !!(senha.texto || senha2.texto || senhaGerente.texto)
    readonly property bool alterado: !soSair && !minhaConta && !lendo
        && (nome.texto !== (editando?.nome || "") || ativo.checked !== (editando ? editando.ativo : true)
            || virarGerente.checked)
    readonly property string alvoUsuario: editando?.id || ""
    property string autorDoCadastro: ""
    // O trabalho compartilhado ainda não abre este cadastro. Nome e escolhas
    // voltam só neste computador, para quem editou e após a autorização.
    readonly property string telaDaCopia: "TelaUsuarios/" + (alvoUsuario || "novo")
    Timer {
        id: espera
        interval: 600
        onTriggered: tela.guardarRascunhoAgora()
    }
    function limparCopia(estado = copia, lugar = telaDaCopia) {
        if (estado) {
            const r = Api.chamar("lembranca_guardar", {tela:lugar, de:autorDoCadastro, estado:null, estadoEsperado:estado})
            if (!r.ok || !(r.dados?.apagado || r.dados?.superada)) {
                ServicosDaTela.avisar("Não foi possível apagar a anotação anterior.", "erro")
                return false
            }
        }
        copia = null
        rascunhoFalhou = false
        estadoDaCopia = ""
        return true
    }
    function guardarRascunhoAgora() {
        espera.stop()
        if (lendo || soSair || minhaConta || gravando || !autorDoCadastro || autorDoCadastro !== ServicosDaTela.idDaPessoa())
            return false
        if (!alterado) return limparCopia()
        const estado = {nome:nome.texto, ativo:ativo.checked, gerente:virarGerente.checked,
                        nomeOriginal:editando?.nome || "", ativoOriginal:editando?.ativo}
        const r = Api.chamar("lembranca_guardar", {tela:telaDaCopia, de:autorDoCadastro, estado:estado})
        rascunhoFalhou = !(r.ok && r.dados?.guardado)
        if (!rascunhoFalhou) copia = estado
        estadoDaCopia = rascunhoFalhou ? "Não foi possível anotar." : "Anotado neste computador."
        return !rascunhoFalhou
    }
    function iniciarEdicao() {
        copia = null
        rascunhoFalhou = false
        estadoDaCopia = ""
        autorDoCadastro = ServicosDaTela.idDaPessoa()
        if (!soSair && autorDoCadastro && !saiu && !cargoPendente) {
            const r = Api.chamar("lembranca_ler", {tela:telaDaCopia})
            const e = r.dados?.estado
            if (r.ok && r.dados?.de === autorDoCadastro && typeof e?.nome === "string") {
                if (editando && (e.nomeOriginal !== editando.nome || e.ativoOriginal !== editando.ativo)) {
                    ServicosDaTela.avisar("O cadastro mudou desde a anotação. Confira antes de alterar.", "info")
                } else {
                    copia = e
                    nome.texto = e.nome
                    if (!gerenteDaBeta && typeof e.ativo === "boolean") ativo.checked = e.ativo
                    virarGerente.checked = !!e.gerente && cabeTornarGerente && podeCriar !== 0
                    estadoDaCopia = "Anotação retomada."
                }
            }
        }
        lendo = false
        if (!soSair) nome.focar()
    }
    function mudou() {
        if (!lendo && !soSair && !minhaConta) espera.restart()
    }

    function antesDeMudar(depois) {
        if (gravando) return
        if (soSair) { depois(); return }
        if (!alterado && !temSenha) {
            guardarRascunhoAgora()
            depois()
            return
        }
        saidaCadastro.depois = depois
        saidaCadastro.open()
    }

    function verPessoa(u) {
        if (!lendo && !minhaConta && u.id === alvoUsuario) {
            mostrarFicha = true
            nome.focar()
            return
        }
        antesDeMudar(() => {
            u = usuarios.find(p => p.id === u.id) || u
            if (u.voce && !u.semSenha && !u.cargoPendente) {
                lendo = true
                espera.stop()
                copia = null
                rascunhoFalhou = false
                minhaConta = true
                editando = u
                mostrarFicha = true
                senha.texto = senha2.texto = senhaGerente.texto = ""
                virarGerente.checked = false
            } else editar(u)
        })
    }

    // No celular, com a ficha na tela, a seta e o Esc voltam à lista (o
    // botão "Voltar à lista" saiu na correção definitiva do botão de
    // retorno, 07/11/2026); senão, voltam à tela de antes.
    function aoEsc(daSeta) {
        if (Tema.estreito && mostrarFicha) {
            if (tela.temSenha)
                ServicosDaTela.avisar("Por segurança, digite a senha de novo ao voltar à ficha.", "info")
            mostrarFicha = false
            lista.forceActiveFocus()
            return
        }
        if (tela.alterado || tela.temSenha || tela.gravando || tela.copia)
            antesDeMudar(() => ServicosDaTela.voltar())
        else
            ServicosDaTela.voltar()
    }

    function carregar() {
        const r = Api.chamar("usuarios_listar", {revisarCadastros: !soSair})
        if (r.ok)
            usuarios = r.dados.filter(u => u.ativo).concat(r.dados.filter(u => !u.ativo))
        else
            ServicosDaTela.avisar(r.erro, "erro")
        // 010 (T021, P2; desenho A §5.5): quantos gerentes quem está na tela ainda pode criar (null fora da Beta).
        const q = Api.chamar("gerentes_que_posso_criar")
        podeCriar = q.ok ? q.dados.quantos : null
        // Parecer 81, B-3b: com 0, o porquê e o que fazer vêm do núcleo (sem mudanças, passar permissões não resolve).
        motivoSemCriar = q.ok && q.dados.motivo ? q.dados.motivo : ""
        // T021 (P4, R10i): criar um gerente também gasta uma mudança da conta; antes da última, a ficha avisa.
        const m = Api.chamar("p4_mudancas_restantes")
        mudancasRestantes = m.ok && typeof m.dados.restantes === "number" ? m.dados.restantes : -1
    }

    property var podeCriar: null
    property string motivoSemCriar: ""
    property int mudancasRestantes: -1
    // Quem está na tela é gerente, e a pessoa aberta ainda não é: dá para torná-la gerente.
    readonly property bool cabeTornarGerente: !!daLoja.usuario?.gerente
                                              && !(editando && editando.gerente) && !saiu && !cargoPendente

    // FALHA-04: chave do salvar (nova ao começar um usuário novo ou editar um).
    property string chave: Api.novaChave()
    // 010 (T018): a pessoa em edição é um gerente da Beta (tem conta de gerente): "Ativo" fica travado.
    readonly property bool gerenteDaBeta: !!(editando && editando.contasDeGerente > 0)
    // 017 (N-1): quem saiu da loja (por vontade, ou por falta de uso) volta com um cadastro novo: neste, o núcleo recusa
    // ativar, tornar gerente e dar senha.
    readonly property bool saiu: !!(editando && editando.saiuDaLoja)
    readonly property bool cargoPendente: !!(editando && editando.cargoPendente)
    readonly property bool semCamposDeSenha: gerenteDaBeta || saiu || cargoPendente
    readonly property bool outroGerente: gerenteDaBeta && !editando.voce && !soSair
    readonly property bool podeAssistir: outroGerente && !!daLoja.usuario?.gerente && !cargoPendente
                                        && !saiu && !!editando.ativo && !!editando.contaParaSubstituir
    Painel {
        id: assistencia
        objectName: "recuperarOutroGerente"
        titulo: "Recuperar acesso"
        property var alvo: null
        property string chave: ""
        property bool enviando: false
        property string erro: ""
        voltarUmPasso: () => enviando
        function limpar() {
            for (const c of [nova, repetida, autor]) {
                c.texto = ""
                c.erro = ""
            }
            erro = ""
        }
        function abrir() {
            if (!tela.podeAssistir || enviando || visible)
                return
            limpar()
            alvo = tela.editando
            chave = Api.novaChave()
            open()
        }
        onOpened: if (nova.visible) corpoAjuda.comecarEm(nova, focarNaSeta)
        onClosed: {
            limpar()
            alvo = null
        }
        function confirmar() {
            if (enviando || !opened || !alvo || !tela.podeAssistir || tela.editando !== alvo || tela.podeCriar === 0)
                return
            for (const c of [nova, repetida, autor])
                c.erro = ""
            if (!nova.texto || nova.texto !== repetida.texto) {
                const c = nova.texto ? repetida : nova
                c.erro = nova.texto ? "As duas senhas não são iguais." : "Digite a nova senha."
                c.focar()
                return
            }
            if (!autor.texto) {
                autor.erro = "Digite sua senha de gerente."
                autor.focar()
                return
            }
            const dados = {contaAntiga: alvo.contaParaSubstituir, nome: alvo.nome,
                           senhaNova: nova.texto, senhaNova2: repetida.texto, senha: autor.texto}
            limpar()
            enviando = true
            Api.gravarDemorado("gerente_criar_substituta", dados, "Recuperando o acesso…", r => {
                enviando = false
                if (!opened || tela.soSair)
                    return
                if (!r.ok) {
                    const campo = {senha: autor, senhaNova: nova, senhaNova2: repetida}[r.campo]
                    if (campo) {
                        campo.erro = r.erro
                        nova.focar()
                    } else {
                        erro = r.erro
                    }
                    return
                }
                close()
                tela.carregar()
                const atual = tela.usuarios.find(u => u.id === r.dados.id)
                if (atual) tela.editar(atual)
                ServicosDaTela.avisar("Acesso recuperado no mesmo cadastro. Use a nova senha para entrar.", "ok")
            }, chave)
        }
        contentItem: ColumnLayout {
            MioloDaJanelinha {
                id: corpoAjuda
                campoAVista: true
                Nota {
                    textFormat: Text.PlainText
                    Layout.fillWidth: true
                    text: assistencia.alvo ? "Se " + assistencia.alvo.nome + " perdeu a senha e o código, peça que crie uma nova senha aqui. O cadastro e o histórico continuam os mesmos. A senha e o código anteriores deixam de valer quando cada caixa receber a mudança. Eles ainda podem abrir cópias antigas." : ""
                }
                Nota {
                    visible: tela.podeCriar === 0 || tela.mudancasRestantes === 1
                    Layout.fillWidth: true
                    text: tela.podeCriar === 0 ? tela.motivoSemCriar || "Sua conta não pode recuperar este acesso agora."
                          : "Esta é a última mudança da sua conta. Depois dela, você não poderá trocar sua senha nem criar gerentes."
                }
                Campo {
                    id: nova
                    objectName: "novaAssistida"
                    visible: tela.podeCriar !== 0
                    Layout.fillWidth: true
                    senha: true
                    maximo: 256
                    rotulo: "Nova senha de " + (assistencia.alvo?.nome || "")
                    onConfirmado: repetida.focar()
                }
                Campo {
                    id: repetida
                    objectName: "novaAssistida2"
                    visible: nova.visible
                    Layout.fillWidth: true
                    senha: true
                    maximo: 256
                    rotulo: "Repita a nova senha"
                    onConfirmado: autor.focar()
                }
                Campo {
                    id: autor
                    objectName: "autorAssistida"
                    visible: nova.visible
                    Layout.fillWidth: true
                    senha: true
                    maximo: 256
                    rotulo: "Senha de " + (tela.daLoja.usuario?.nome || "") + " para autorizar"
                    onConfirmado: assistencia.confirmar()
                }
                TextoErro { text: assistencia.erro }
            }
            Botao {
                objectName: "confirmarAssistida"
                visible: nova.visible
                enabled: !assistencia.enviando
                Layout.alignment: Qt.AlignRight
                text: "Recuperar acesso"
                onClicked: assistencia.confirmar()
            }
        }
    }

    Painel {
        id: retirada
        objectName: "retiradaGerente"
        width: Math.min(540, Tema.largura - 24)
        property var alvo: null
        property bool excluir: false
        property bool manterCaixa: false
        property bool promover: false
        property bool gravando: false
        property var resultado: null
        property string chave: ""
        property string erro: ""
        titulo: resultado && resultado.anulada ? "Mudanças anuladas" :
                resultado ? "Acesso atualizado" : promover ? "Confirmar como gerente?" : manterCaixa ? "Manter como caixa?" :
                excluir ? "Excluir usuário da loja?" : "Passar gerente para caixa?"
        Timer {
            interval: 1500
            repeat: true
            running: retirada.opened && !!retirada.resultado && !retirada.resultado.anulada
                     && !!retirada.resultado.eventos && retirada.resultado.eventos.length > 0
            onTriggered: {
                const r = Api.chamar("usuario_retirada_estado", {eventos: retirada.resultado.eventos})
                if (!r.ok) {
                    retirada.erro = r.erro
                    stop()
                    return
                }
                retirada.resultado = Object.assign({}, retirada.resultado, r.dados)
                if (r.dados.anulada) tela.carregar()
            }
        }
        function abrir(paraExcluir, confirmarGerente) {
            if (gravando || tela.soSair || (!tela.outroGerente && !tela.cargoPendente)) return
            promover = tela.cargoPendente && confirmarGerente === true
            manterCaixa = tela.cargoPendente && !promover
            senhaDoCaixa.texto = ""
            alvo = tela.editando
            excluir = paraExcluir
            resultado = null
            chave = Api.novaChave()
            erro = ""
            blocoRetirada.comecarSenha()
            open()
        }
        onOpened: promover ? senhaDoCaixa.focarSempre() : blocoRetirada.focarSenha()
        onClosed: { blocoRetirada.comecarSenha(); senhaDoCaixa.texto = "" }
        function confirmar() {
            if (gravando || resultado || !alvo || !opened) return
            const pedido = { id: alvo.id, chaveOperacao: chave }
            if (!promover) pedido.destino = manterCaixa ? "manter_caixa" : excluir ? "excluir" : "caixa"
            const dados = blocoRetirada.tomarSenha(pedido)
            if (!dados) return
            if (promover) {
                dados.senhaCaixa = senhaDoCaixa.texto
                senhaDoCaixa.texto = ""
            }
            gravando = true
            erro = ""
            const terminar = r => {
                gravando = false
                if (!opened || tela.soSair) return
                if (!r.ok) {
                    if (r.campo === "senha" || r.campo === "gerente") blocoRetirada.recusarSenha(r)
                    else erro = r.erro
                    return
                }
                resultado = r.dados
                tela.carregar()
                ServicosDaTela.atualizarEstado()
                const atual = tela.usuarios.find(u=>u.id===alvo.id)
                if (atual) tela.editar(atual)
            }
            if (promover) Api.gravarDemorado("usuario_confirmar_gerencia", dados, "Confirmando o cargo…", terminar, chave)
            else Api.gravarDemorado("usuario_retirar_gerencia", dados, "Atualizando o acesso…", terminar, chave)
        }
        contentItem: ColumnLayout {
            spacing: 14
            Nota {
                Layout.fillWidth: true
                visible: !(retirada.resultado && retirada.resultado.anulada)
                text: !retirada.alvo ? "" : retirada.promover ?
                    retirada.alvo.nome + " passa a autorizar ações de gerente com a senha atual de caixa." : retirada.manterCaixa ?
                    retirada.alvo.nome + " continua como caixa com a última senha de caixa. A promoção será cancelada." :
                    retirada.alvo.nome + (retirada.excluir
                    ? " perde o acesso à loja. O histórico e os rascunhos ficam guardados."
                    : " continua como caixa com a mesma senha. Essa senha deixa de autorizar ações de gerente.")
            }
            Nota {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                objectName: "avisoCopiaAnterior"
                visible: !(retirada.resultado && retirada.resultado.anulada)
                Layout.fillWidth: true
                text: "A senha antiga ainda pode abrir as cópias anteriores. A mudança protege as próximas cópias em cada caixa que já recebeu o aviso."
            }
            Nota {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                objectName: "caixasSemConfirmacao"
                visible: !!retirada.resultado && !retirada.promover
                Layout.fillWidth: true
                text: {
                    if (retirada.resultado && retirada.resultado.anulada)
                        return "As duas tentativas foram anuladas. Os gerentes mantêm o acesso."
                    const lista = retirada.resultado && retirada.resultado.pendentes
                    if (!lista) return "Ainda não foi possível conferir os outros caixas."
                    return lista.length ? "Aguardando confirmação de " + lista.join(", ") + "." : "Todos os caixas confirmaram."
                }
            }
            Campo {
                id: senhaDoCaixa
                objectName: "senhaAtualDoCaixa"
                visible: retirada.promover && !retirada.resultado
                senha: true
                maximo: 256
                rotulo: "Senha atual do caixa"
                Layout.fillWidth: true
                onConfirmado: blocoRetirada.focarSenha()
            }
            BlocoDaSenha {
                id: blocoRetirada
                visible: !retirada.resultado
                Layout.fillWidth: true
                onSenhaConfirmada: retirada.confirmar()
            }
            TextoErro { text: retirada.erro }
            Botao {
                Layout.alignment: Qt.AlignRight
                text: retirada.resultado ? "Concluir" : retirada.promover ? "Confirmar como gerente" : retirada.manterCaixa ? "Manter como caixa" :
                      retirada.excluir ? "Excluir usuário" : "Passar para caixa"
                tipo: retirada.excluir && !retirada.resultado ? "perigoSuave" : "principal"
                enabled: !retirada.gravando
                onClicked: retirada.resultado ? retirada.close() : retirada.confirmar()
            }
        }
    }

    Painel {
        id: juncao
        objectName: "confirmacaoJuncao"
        width: Math.min(570, Tema.largura - 24)
        titulo: resultado ? "Cadastros reunidos" : "Juntar cadastros"
        property var pessoa: null
        property var opcoes: []
        property var previa: null
        property var resultado: null
        property bool gravando: false
        property string chave: ""
        property string erro: ""
        readonly property var outra: opcoes.length === 1 ? opcoes[0] : opcoes[escolha.indice]

        function abrir(u,lista) {
            if (gravando || tela.soSair || !lista.length) return
            pessoa = u
            opcoes = lista
            previa = null
            resultado = null
            erro = ""
            chave = Api.novaChave()
            escolha.indice = -1
            limpar()
            open()
        }
        function limpar() {
            senhaJuncao.comecarSenha()
            atualJuncao.texto = ""
            cargo.indice = -1
            taxa.indice = -1
        }
        onOpened: if (opcoes.length === 1) senhaJuncao.focarSenha()
        onClosed: {
            limpar()
            previa = null
            resultado = null
            pessoa = null
            opcoes = []
        }
        function confirmar() {
            if (gravando || !opened || tela.soSair || resultado) return
            if (!outra) { erro = "Escolha o segundo cadastro."; return }
            const pedido = {id:pessoa.id, outro:outra.id}
            if (previa) {
                if (previa.escolherCargo && cargo.indice < 0) { erro = "Escolha o cargo."; return }
                if (previa.escolherTaxa && taxa.indice < 0) { erro = "Escolha a taxa para as próximas vendas."; return }
                pedido.conferencia = previa
                pedido.chaveOperacao = chave
                if (previa.escolherTaxa) pedido.taxaDe = taxa.indice === 0 ? pessoa.id : outra.id
                if (previa.escolherCargo) pedido.cargo = cargo.indice === 1 ? "gerente" : "caixa"
                if (atualJuncao.visible) pedido.senhaCaixa = atualJuncao.texto
            }
            const dados = senhaJuncao.tomarSenha(pedido)
            if (!dados) return
            atualJuncao.texto = ""
            gravando = true
            erro = ""
            const fim = r => {
                gravando = false
                if (!opened || tela.soSair) return
                if (!r.ok) {
                    if (r.campo === "gerente" || r.campo === "senha") senhaJuncao.recusarSenha(r)
                    else erro = r.erro
                    if (r.campo === "conferencia") { previa = null; limpar() }
                    return
                }
                if (!previa) {
                    previa = r.dados
                    cargo.indice = -1
                    taxa.indice = -1
                    return
                }
                resultado = r.dados
                previa = null
                limpar()
                tela.carregar()
                ServicosDaTela.atualizarEstado()
                const u = tela.usuarios.find(u=>u.id===resultado.id)
                if (u) tela.editar(u)
                else tela.novo()
            }
            if (previa) Api.gravarDemorado("usuario_juntar", dados, "Fazendo a cópia e juntando os cadastros…", fim, chave)
            else Api.chamarDemorado("usuario_conferir_juncao", dados, "Conferindo os cadastros…", fim)
        }
        Timer {
            interval: 1500
            repeat: true
            running: juncao.opened && !!juncao.resultado && juncao.resultado.eventos.length > 0
            onTriggered: {
                const r = Api.chamar("usuario_retirada_estado", {eventos:juncao.resultado.eventos})
                if (r.ok) juncao.resultado = Object.assign({},juncao.resultado,r.dados)
                else { juncao.erro = r.erro; stop() }
            }
        }
        contentItem: ColumnLayout {
            spacing: 12
            enabled: !juncao.gravando
            MioloDaJanelinha {
                espacoDoMiolo: 12
                Selecao {
                    id: escolha
                    visible: juncao.opcoes.length > 1 && !juncao.previa && !juncao.resultado
                    rotulo: "Segundo cadastro"
                    modelo: juncao.opcoes.map(u=>u.nome)
                    Layout.fillWidth: true
                }
                Nota {
                    readonly property bool ehAviso: true
                    ProtecaoAviso { visible: !!juncao.resultado && juncao.resultado.pendentes.length > 0 }
                    Layout.fillWidth: true
                    text: {
                        if (juncao.resultado) {
                            const r = juncao.resultado
                            // Outro caixa pode ter decidido antes: a junção daqui não vale, ou a pessoa ficou em outro cadastro.
                            if (r.anulada || r.aviso)
                                return r.aviso || "Esta junção não valeu: outro computador mudou estes cadastros antes. Confira a lista de usuários."
                            return "Cópia guardada. " + (r.pendentes.length ? "Falta confirmar em" : "Todos os caixas confirmaram.")
                        }
                        if (!juncao.outra || !juncao.pessoa) return "Junte somente cadastros da mesma pessoa."
                        const nomes = juncao.pessoa.nome + " e " + juncao.outra.nome
                        if (!juncao.previa) return "Confira se " + nomes + " são a mesma pessoa. A senha do gerente libera a conferência das taxas e dos cargos."
                        return nomes + " passarão a usar o cadastro de " + juncao.previa.nome +
                            " com a senha mais recente. O Rustinho fará uma cópia antes e manterá o histórico e os rascunhos."
                    }
                }
                // A relação pode ultrapassar a janela. O aviso fica protegido e os nomes permitem rolar.
                Nota {
                    visible: !!juncao.resultado && juncao.resultado.pendentes.length > 0
                    Layout.fillWidth: true
                    text: visible ? juncao.resultado.pendentes.join(", ") + "." : ""
                }
                Nota {
                    readonly property bool ehAviso: true
                    ProtecaoAviso {}
                    objectName: "avisoDoCodigoDaJuncao"
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: juncao.resultado && !juncao.resultado.anulada ? juncao.resultado.avisoDoCodigo || "" : ""
                }
                Selecao {
                    id: cargo
                    objectName: "cargoJuncao"
                    visible: !!juncao.previa && juncao.previa.escolherCargo
                    rotulo: "Cargo após juntar"
                    modelo: ["Caixa","Gerente"]
                    Layout.fillWidth: true
                    onIndiceChanged: atualJuncao.texto = ""
                }
                Selecao {
                    id: taxa
                    objectName: "taxaJuncao"
                    visible: !!juncao.previa && juncao.previa.escolherTaxa
                    rotulo: "Comissão nas próximas vendas"
                    modelo: juncao.previa ? [juncao.previa.primeira,juncao.previa.segunda] : []
                    Layout.fillWidth: true
                }
                Nota {
                    visible: !!juncao.previa && (juncao.pessoa.gerente || (juncao.outra && juncao.outra.gerente))
                    Layout.fillWidth: true
                    readonly property bool ehAviso: true
                    ProtecaoAviso {}
                    text: "A senha antiga ainda pode abrir cópias anteriores, inclusive a cópia feita antes de juntar."
                }
                Campo {
                    id: atualJuncao
                    objectName: "senhaCaixaJuncao"
                    visible: cargo.visible && cargo.indice === 1 && !!juncao.previa && juncao.previa.senhaDeCaixa
                    rotulo: "Senha atual do caixa"
                    senha: true
                    maximo: 256
                    Layout.fillWidth: true
                    onConfirmado: senhaJuncao.focarSenha()
                }
                BlocoDaSenha {
                    id: senhaJuncao
                    visible: !juncao.resultado
                    Layout.fillWidth: true
                    onSenhaConfirmada: juncao.confirmar()
                }
            }
            TextoErro { text: juncao.erro; Layout.fillWidth: true }
            Botao {
                Layout.alignment: Qt.AlignRight
                text: juncao.resultado ? "Concluir" : juncao.previa ? "Confirmar e juntar" : "Conferir"
                onClicked: juncao.resultado ? juncao.close() : juncao.confirmar()
            }
        }
    }

    property bool rolarAteConfirmacao: false
    Timer {
        id: fimDaRolagem
        interval: 800
        onTriggered: tela.rolarAteConfirmacao = false
    }
    // Parecer 81, B-4: rola a ficha até o campo ficar inteiro à vista (o Enter e o "Tornar gerente" levam a um campo
    // que pode estar abaixo da parte visível).
    function mostrarNaFicha(item) {
        const f = rolagemDaFicha.contentItem
        if (!item || !f || f.contentY === undefined)
            return
        const p = item.mapToItem(f.contentItem, 0, 0)
        if (p.y + item.height > f.contentY + f.height)
            f.contentY = Math.max(0, Math.min(p.y + item.height + Tema.e2 - f.height, f.contentHeight - f.height))
        else if (p.y < f.contentY)
            f.contentY = Math.max(0, p.y - Tema.e2)
    }

    Painel {
        id: saidaCadastro
        objectName: "saidaDoCadastro"
        property var depois: null
        titulo: "Sair do cadastro?"
        width: Math.min(Tema.medida.janelinha, Tema.largura - Tema.e3 * 2)
        padding: Tema.estreito ? Tema.e4 : Tema.e6
        onOpened: if (anotar.visible) anotar.forceActiveFocus()
        function seguir(guardar) {
            if (tela.soSair || !opened) return
            if (guardar ? !tela.guardarRascunhoAgora() : !tela.limparCopia()) {
                if (guardar) ServicosDaTela.avisar("Não foi possível anotar. O cadastro continua aqui.", "erro")
                return
            }
            espera.stop()
            tela.lendo = true
            close()
            if (depois) depois()
        }
        contentItem: ColumnLayout {
            spacing: Tema.e3
            Nota {
                text: tela.alterado ? "Anote para continuar neste computador. As senhas não ficam guardadas."
                                    : "Se descartar, a senha digitada será perdida."
                Layout.fillWidth: true
            }
            Flow {
                spacing: Tema.e2
                layoutDirection: Qt.RightToLeft
                Layout.fillWidth: true
                Botao {
                    text: "Salvar"
                    onClicked: {
                        saidaCadastro.close()
                        tela.salvar(false, saidaCadastro.depois)
                    }
                }
                Botao {
                    id: anotar
                    text: "Anotar"
                    visible: tela.alterado
                    tipo: "secundario"
                    onClicked: saidaCadastro.seguir(true)
                }
                Botao {
                    text: "Descartar"
                    tipo: "perigo"
                    onClicked: saidaCadastro.seguir(false)
                }
            }
        }
    }

    // Quem anda pelo teclado (o Tab, ou o Enter que passa ao campo seguinte) pode chegar a um campo fora da parte
    // visível da ficha (janela baixa): a ficha rola até o campo inteiro (com o rótulo dele).
    Connections {
        target: ServicosDaTela
        function onActiveFocusItemChanged() {
            const coluna = nome.parent
            let item = ServicosDaTela.activeFocusItem
            while (item && item.parent !== coluna)
                item = item.parent
            if (item)
                tela.mostrarNaFicha(item)
        }
    }

    // Parecer 83, B-N2: volta a ficha ao começo (o "Novo" e a escolha de outro usuário levam ao nome, no topo).
    function topoDaFicha() {
        const f = rolagemDaFicha.contentItem
        if (f && f.contentY !== undefined)
            f.contentY = 0
    }

    function novo() {
        lendo = true
        minhaConta = false
        espera.stop()
        chave = Api.novaChave()
        mostrarFicha = true
        editando = null
        // Parecer 83, B-N2: a ficha nova começa do topo, sem rolagem pendente.
        rolarAteConfirmacao = false
        topoDaFicha()
        nome.texto = ""
        ativo.checked = true
        senha.texto = ""
        senha2.texto = ""
        virarGerente.checked = false
        senhaGerente.texto = ""
        limparErros()
        iniciarEdicao()
    }

    function editar(u) {
        lendo = true
        minhaConta = false
        espera.stop()
        chave = Api.novaChave()
        mostrarFicha = true
        editando = u
        rolarAteConfirmacao = false
        topoDaFicha()
        nome.texto = u.nome
        ativo.checked = u.ativo
        senha.texto = ""
        senha2.texto = ""
        virarGerente.checked = false
        senhaGerente.texto = ""
        limparErros()
        iniciarEdicao()
    }

    function limparErros() {
        nome.erro = ""
        senha.erro = ""
        senha2.erro = ""
        senhaGerente.erro = ""
    }

    readonly property var daLoja: ServicosDaTela.estado
    // `criarESair`: a pessoa já viu que a saída dela passa a valer com este gerente.
    function salvar(criarESair, depois) {
        if (cargoPendente || soSair || minhaConta || gravando) return
        if (virarGerente.checked && daLoja.saidaEsperando && criarESair !== true) {
            // 017 (desenho v2 §2.1; V14-B6).
            ServicosDaTela.confirmarComManter("Criar este gerente?", "Sua saída vai valer quando este gerente for criado.",
                                              "Criar e sair", () => tela.salvar(true, depois), "perigo", "Cancelar")
            return
        }
        limparErros()
        // T023 (parecer 116, M-4): "Tornar gerente" cria a conta de gerente (o cadeado leva alguns segundos): a gravação
        // roda fora da linha da janela, com a espera na tela.
        espera.stop()
        if (alterado) guardarRascunhoAgora()
        const dono = autorDoCadastro, anotacao = copia, lugar = telaDaCopia
        gravando = true
        ServicosDaTela.chamarGerenteDemorado("usuario_salvar", {
            id: editando ? editando.id : "",
            nome: nome.texto,
            ativo: ativo.checked,
            senha: senha.texto,
            senha2: senha2.texto,
            // 010 (T009, P0): virar gerente (sem marcar, o papel não muda).
            gerente: virarGerente.checked ? true : undefined,
            senha_gerente: virarGerente.checked ? senhaGerente.texto : ""
        }, "Salvando…", r => {
            gravando = false
            if (dono !== ServicosDaTela.idDaPessoa()) return
            if (r.ok) {
                // A conferência de acesso roda antes desta resposta. Em Criar e sair,
                // ela já pode ter fechado a ficha de quem deixou de ser gerente.
                limparCopia(anotacao, lugar)
                senha.texto = senha2.texto = senhaGerente.texto = ""
                if (soSair) {
                    if (criarESair !== true) return
                    // Se a sessão acabou, a recusa encaminha à entrada com o motivo.
                    Api.chamar("usuarios_listar", {revisarCadastros:false})
                } else {
                    ServicosDaTela.avisar(editando ? "Usuário alterado." : "Usuário criado.", "ok")
                    carregar()
                }
                ServicosDaTela.atualizarEstado()
                // 017: a saída que esperava valeu. Quem saiu da loja já está voltando para a entrada, com o motivo; quem
                // deixou de ser gerente continua, no Início.
                const eu = daLoja.usuario
                if (criarESair === true && !(eu && eu.gerente)) {
                    if (eu && ServicosDaTela.trocarPara("TelaInicio"))
                        ServicosDaTela.avisar("Pronto: a loja tem outro gerente, e agora você é operador.", "ok")
                    return
                }
                if (soSair) return
                const salvo = usuarios.find(u => u.id === r.dados.id)
                if (salvo) {
                    editar(salvo)
                    lista.irParaLinha(usuarios.indexOf(salvo))
                } else lendo = true
                if (Tema.estreito)
                    mostrarFicha = false
                if (depois) depois()
            } else if (!soSair) {
                const campos = { nome: nome, senha: senha, senha2: senha2, senha_gerente: senhaGerente }
                const alvo = campos[r.campo]
                if (alvo) {
                    alvo.erro = r.erro
                    alvo.focar()
                } else {
                    ServicosDaTela.avisar(r.erro, "erro")
                }
            }
        }, chave)
    }

    function quando(iso) {
        if (!iso)
            return "nunca entrou"
        const d = new Date(iso)
        const hoje = new Date(), ontem = new Date()
        ontem.setDate(hoje.getDate() - 1)
        const quando = d.toDateString() === hoje.toDateString() ? "Hoje"
                     : d.toDateString() === ontem.toDateString() ? "Ontem" : Qt.formatDate(d, "dd/MM/yyyy")
        return quando + ", " + Qt.formatTime(d, "HH:mm")
    }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active && colunaDaFicha.visible && !tela.gravando && !ServicosDaTela.temJanelinhaAberta
        onActivated: tela.salvar()
    }
    function configuracoes(secao) {
        ServicosDaTela.abrir("TelaConfiguracoes", {secao:secao})
    }

    ColumnLayout {
        id: linhaDaTela
        width: Math.min(Tema.medida.ficha, tela.width - 2 * Tema.medida.margem)
        x: (tela.width - width) / 2
        y: Tema.fino ? Tema.margem - Tema.e3 : Tema.medida.topo
        height: tela.height - y
        spacing: Tema.medio ? Tema.e3 : Tema.medida.entreCartoes

        Cabecalho {
            id: topo
            // A ficha para no meio da janela larga; a seta e o título ficam no canto, como em todas as telas (D-V1).
            Layout.leftMargin: Tema.medida.margem - linhaDaTela.x
            Layout.rightMargin: Layout.leftMargin
            readonly property bool naFicha: !tela.soSair && Tema.estreito && tela.mostrarFicha
            titulo: "Usuários"
            sensivel: !naFicha
            subtitulo: naFicha ? "" : tela.soSair ? "Para trocar de pessoa no caixa, toque em Sair."
                                   : "Cada pessoa entra com o próprio nome e senha. Algumas ações exigem autorização de um gerente."
            Layout.fillWidth: true
            // R1 / D-AUD-3 (decisão do proprietário, 25/11/2026): "Sair" encerra a sessão de
            // quem está usando e volta à entrada, sem fechar o Rustinho: outra pessoa assume
            // o caixa com o próprio usuário (cada venda fica no nome de quem fez).
            Botao {
                id: sairDaConta
                visible: !topo.naFicha
                objectName: "botaoSairDaConta"
                text: "Sair"
                icone: "sair"
                tipo: tela.soSair ? "principal" : "secundario"
                onClicked: tela.antesDeMudar(() => ServicosDaTela.trocarUsuario())
            }
            Botao {
                visible: !tela.soSair && !topo.naFicha
                text: "Novo usuário"
                pequeno: Tema.fino
                icone: "mais"
                onClicked: tela.antesDeMudar(() => tela.novo())
            }
        }

        Faixa {
            visible: tela.soSair
            Layout.fillWidth: true
            titulo: tela.daLoja.usuario?.nome || ""
            Nota {
                text: "Para criar, desativar ou alterar um usuário, informe a senha de um gerente."
                Layout.fillWidth: true
            }
            RowLayout {
                Layout.fillWidth: true
                Chip { texto: "Caixa" }
                Item { Layout.fillWidth: true }
                Botao {
                    objectName: "botaoUsuariosComGerente"
                    text: "Mexer nos usuários"
                    icone: "cadeado"
                    pequeno: Tema.fino
                    tipo: "secundario"
                    onClicked: ServicosDaTela.comGerente("usuarios", () => {
                        tela.soSair = false
                        tela.carregar()
                        tela.abrirPessoaIndicada()
                    })
                }
            }
        }
        Item { visible: tela.soSair; Layout.fillHeight: true }
        RowLayout {
            id: corpo
            visible: !tela.soSair
            spacing: Tema.medida.entreCartoes
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: 0
            Layout.maximumHeight: Infinity
            Layout.alignment: Qt.AlignTop

            SuperficieCartao {
                id: pessoas
                visible: !Tema.estreito || !tela.mostrarFicha
                Layout.fillWidth: true
                Layout.preferredWidth: Tema.medida.janelinhaSenha
                Layout.horizontalStretchFactor: 3
                Layout.alignment: Qt.AlignTop
                Layout.fillHeight: true
                Layout.maximumHeight: grupo.implicitHeight + folga * 2
                Layout.bottomMargin: Tema.margem
                readonly property real folga: Tema.estreito ? Tema.e4 : Tema.e6
                ColumnLayout {
                    id: grupo
                    y: pessoas.folga
                    width: pessoas.width
                    height: Math.max(0, pessoas.height - pessoas.folga * 2)
                    spacing: Tema.e2
                    Titulo {
                        text: "Pessoas da loja"
                        font: Tema.letra.tituloCartao
                        Layout.leftMargin: pessoas.folga
                    }
                    ListaBase {
                        id: lista
                        objectName: "listaDeUsuarios"
                        model: tela.usuarios
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.preferredHeight: Math.max(count * Tema.medida.linhaDupla, contentHeight)
                        footer: Item { objectName: "fimDeListaDeUsuarios" }
                        delegate: LinhaBase {
                            id: linha
                            required property var modelData
                            required property int index
                            readonly property var u: modelData
                            readonly property bool aberto: tela.alvoUsuario === u.id
                            ordemDaLinha: index
                            duasLinhas: true
                            linhaAberta: aberto
                            nomeDaLinha: [pessoa.text, cargoUsuario.text, acesso.text, aviso.texto].filter(Boolean).join(", ")
                            onAbriuLinha: tela.verPessoa(u)
                            IconeCirculo { nome: "pessoa"; tamanho: Tema.medida.campo }
                            ColumnLayout {
                                spacing: Tema.e1
                                Layout.fillWidth: true
                                Text {
                                    id: pessoa
                                    // 017 (A-5): quem saiu da loja já vem do núcleo com "(saiu)" no nome.
                                    text: (linha.u.nomeNaLista || linha.u.nome) + (linha.u.voce ? "  (você)" : "")
                                          + (linha.u.ativo || linha.u.saiuDaLoja ? "" : "  · desativado")
                                    textFormat: Text.PlainText
                                    color: linha.corDoNome
                                    font: linha.letraDoNome
                                    wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                }
                                RowLayout {
                                    spacing: Tema.e1
                                    Layout.fillWidth: true
                                    Text {
                                        id: cargoUsuario
                                        text: linha.u.gerente ? "Gerente ·" : "Caixa ·"
                                        color: linha.corDoApoio
                                        font: Tema.letra.apoio
                                    }
                                    Text {
                                        id: acesso
                                        text: tela.quando(linha.u.ultimoAcesso) + (linha.u.semSenha ? "  ·  ainda sem senha" : "")
                                              + (linha.u.possiveisDuplicatas?.length ? "  ·  conferir cadastro" : "")
                                              + (linha.u.cargoPendente ? "  ·  conferir cargo" : "")
                                        textFormat: Text.PlainText
                                        color: linha.corDoApoio
                                        font: Tema.letra.apoio
                                        wrapMode: Text.Wrap
                                        Layout.fillWidth: true
                                    }
                                }
                            }
                            Chip {
                                id: aviso
                                texto: linha.u.contasDeGerente > 1 ? "Duas contas" : linha.u.senhaFraca ? "Senha curta" : ""
                                funcao: linha.u.contasDeGerente > 1 ? "erro" : linha.u.senhaFraca ? "atencao" : "neutro"
                            }
                        }
                    }
                    LinkAcao {
                        objectName: "permissoesDoGerente"
                        text: "Permissões do gerente"
                        Layout.leftMargin: pessoas.folga
                        onClicked: tela.configuracoes("gerente")
                    }
                    // 010 (T021, P6; desenho A §9.4, B-23, doc 23 R7): a loja sem gerente não tem remédio na Beta; a tela
                    // previne recomendando um segundo gerente enquanto a loja tem um só (com conta de gerente).
                    Nota {
                        Layout.leftMargin: pessoas.folga
                        Layout.rightMargin: pessoas.folga
                        id: segundoGerente
                        objectName: "notaSegundoGerente"
                        visible: tela.gerenteUnico && !ServicosDaTela.abismoServe
                        text: "Recomendado: ter pelo menos dois gerentes. Com um só, se ele não puder mais entrar, ninguém "
                              + "aprova computadores nem cria gerentes nesta loja."
                        Layout.fillWidth: true
                    }
                }
            }
            Faixa {
                visible: tela.minhaConta && (!Tema.estreito || tela.mostrarFicha)
                Layout.fillWidth: true
                Layout.preferredWidth: Tema.medida.janelinha
                Layout.horizontalStretchFactor: 4
                Layout.alignment: Qt.AlignTop
                titulo: tela.editando?.nome || ""
                Chip { texto: tela.editando?.gerente ? "Gerente" : "Caixa" }
                Nota { text: tela.quando(tela.editando?.ultimoAcesso); Layout.fillWidth: true }
                Nota {
                    visible: !!tela.editando?.gerente
                    text: "Para trocar sua senha, abra Configurações e escolha Loja."
                    Layout.fillWidth: true
                }
                LinkAcao {
                    visible: !!tela.editando?.gerente
                    text: "Trocar minha senha"
                    onClicked: tela.configuracoes("loja")
                }
                Botao {
                    text: tela.editando?.gerente ? "Alterar nome" : "Alterar usuário"
                    tipo: "secundario"
                    pequeno: true
                    onClicked: tela.editar(tela.editando)
                }
            }

            // Revisão 31, M5: a ficha rola quando não cabe (com "Tornar gerente" marcado, o "Salvar" passava da borda).
            // Parecer 81, B-4: o "Salvar" fica no pé, fora da parte que rola, sempre à vista. A parte que
            // rola só cresce até o tamanho da ficha (o pé fica logo abaixo dela, não no fim da janela).
            Item {
                id: colunaDaFicha
                // O corte do vão dos avisos não passa pelo pé nem por um campo: a ficha acaba no corte e rola, com o pé logo abaixo
                // dele ou, sem lugar ali, logo acima.
                readonly property real corte: tela.corte > 0 ? tela.corte - linhaDaTela.y - corpo.y - y : 0
                readonly property real lugarDoPe: {
                    const alto = peDaFicha.height, y = Math.max(0, Math.min(rolagemDaFicha.contentHeight + Tema.e2, height - Tema.margem - alto))
                    return corte <= 0 || y + alto <= corte ? y : corte + alto <= height ? corte : corte - alto - Tema.e1
                }
                visible: !tela.minhaConta && !tela.soSair && (!Tema.estreito || tela.mostrarFicha)
                onVisibleChanged: if (!visible) {
                    senha.texto = senha2.texto = senhaGerente.texto = ""
                    senha.erro = senha2.erro = senhaGerente.erro = ""
                }
                Layout.fillWidth: true
                Layout.preferredWidth: Tema.medida.janelinha
                Layout.horizontalStretchFactor: 4
                Layout.fillHeight: true
                // Chegou um aviso e a ficha encolheu: o campo em uso continua à vista.
                SeguirFoco { rolagem: rolagemDaFicha.contentItem }
                ScrollView {
                    ArrastoLista {}
                    id: rolagemDaFicha
                    objectName: "rolagemDaFicha"
                    width: parent.width
                    height: Math.max(0, Math.min(contentHeight, colunaDaFicha.lugarDoPe - Tema.e2))
                    contentWidth: availableWidth
                    clip: true
                    // Os campos do "Tornar gerente" entram no layout depois da marca: a ficha rola quando ela cresce.
                    onContentHeightChanged: if (tela.rolarAteConfirmacao) tela.mostrarNaFicha(senhaGerente)
                    onHeightChanged: if (tela.rolarAteConfirmacao) tela.mostrarNaFicha(senhaGerente)
                    Faixa {
                        width: rolagemDaFicha.availableWidth
                        titulo: tela.editando ? (tela.editando.gerente ? "Alterar gerente" : "Alterar usuário") : "Novo usuário"
                        preenchimento: Tema.estreito ? Tema.e4 : Tema.e6
                        enabled: !tela.gravando
                        Campo {
                            id: nome
                            corretor: "usuario_salvar"
                            valorEnviado: d => d.nome
                            rotulo: "Nome"
                            dica: "Como aparece na tela de entrada"
                            maximo: 40
                            Layout.fillWidth: true
                            onEditado: tela.mudou()
                            onConfirmado: tela.semCamposDeSenha ? tela.salvar() : senha.focar()
                        }
                        Flow {
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Marcar {
                                id: ativo
                                objectName: "usuarioAtivo"
                                text: "Ativo (pode entrar no Rustinho)"
                                // 010 (T018; desenho A §8.2 e §8.4, B-8): um gerente da Beta (com conta) não é desativado pelo cadastro.
                                enabled: !tela.gerenteDaBeta && !virarGerente.checked
                                onCheckedChanged: tela.mudou()
                                visible: !tela.saiu
                            }
                            // 010 (T009, P0; T005 P5, G8): tornar a pessoa gerente. Numa loja da Beta, isso cria a conta de gerente
                            // dela: a senha de gerente dela vai nos campos de senha abaixo, e um gerente confirma com a senha dele.
                            Marcar {
                                id: virarGerente
                                objectName: "virarGerente"
                                // Revisão 31, B-16 e B-17: só para o gerente na tela; ao desmarcar, a senha digitada sai.
                                // Durante a entrada e a saída o estado pode estar sem usuário (A12 do telas_seta_esc).
                                // T021 (P2): sem mais gerentes para criar, a opção some, e a nota abaixo diz o que fazer.
                                visible: tela.cabeTornarGerente && tela.podeCriar !== 0
                                text: "Tornar gerente"
                                // Parecer 77, B-8: um gerente fica sempre ativo (o núcleo recusa um gerente inativo): ao marcar, o
                                // "Ativo" é marcado junto.
                                onCheckedChanged: {
                                    tela.mudou()
                                    if (checked) {
                                        ativo.checked = true
                                        // Parecer 81, B-4: os campos novos aparecem abaixo; a ficha rola até o último deles (agora e
                                        // quando o layout crescer, por um instante).
                                        tela.rolarAteConfirmacao = true
                                        fimDaRolagem.restart()
                                        Qt.callLater(tela.mostrarNaFicha, senhaGerente)
                                    } else {
                                        tela.rolarAteConfirmacao = false
                                        senhaGerente.texto = ""
                                    }
                                }
                            }
                        }
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            objectName: "notaSaiuDaLoja"
                            visible: tela.saiu
                            text: "Esta pessoa saiu da loja. Para ela voltar, crie um usuário novo."
                            Layout.fillWidth: true
                        }
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            objectName: "notaSemSenha"
                            visible: !!(tela.editando && tela.editando.semSenha)
                            text: "Esta pessoa ainda não tem senha. Crie a senha dela aqui embaixo."
                            Layout.fillWidth: true
                        }
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            objectName: "notaGerenteTravado"
                            visible: tela.gerenteDaBeta
                            text: tela.editando && tela.editando.voce
                                  ? "Para deixar de ser gerente ou sair da loja, use 'Minha conta' em Configurações, na aba Loja."
                                  : "Para mudar o acesso desta pessoa, confirme com a senha de outro gerente."
                            Layout.fillWidth: true
                        }
                        Flow {
                            Layout.fillWidth: true
                            visible: tela.outroGerente
                            spacing: Tema.e2
                            Botao {
                                objectName: "assistirGerente"
                                visible: tela.podeAssistir
                                text: "Perdeu a senha e o código"
                                tipo: "secundario"
                                onClicked: assistencia.abrir()
                            }
                            Botao {
                                objectName: "retirarCargo"
                                text: "Passar para caixa"
                                tipo: "secundario"
                                onClicked: retirada.abrir(false)
                            }
                            Botao {
                                objectName: "excluirGerente"
                                text: "Excluir usuário"
                                tipo: "perigoSuave"
                                onClicked: retirada.abrir(true)
                            }
                        }
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            objectName: "avisoCargoPendente"
                            visible: tela.cargoPendente
                            Layout.fillWidth: true
                            text: "Um caixa trocou a senha enquanto outro promoveu esta pessoa a gerente. Até a decisão de um gerente, ela só pode entrar como caixa."
                        }
                        Botao {
                            objectName: "confirmarCargoCaixa"
                            visible: tela.cargoPendente
                            text: "Manter como caixa"
                            tipo: "secundario"
                            onClicked: retirada.abrir(false)
                        }
                        Botao {
                            objectName: "confirmarCargoGerente"
                            visible: tela.cargoPendente
                            text: "Confirmar como gerente"
                            tipo: "secundario"
                            onClicked: retirada.abrir(false, true)
                        }
                        // Nome parecido não é prova de que os dois cadastros são da mesma pessoa.
                        Nota {
                            id: avisoDuplicatas
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            objectName: "notaDuasContas"
                            readonly property var parecidos: tela.editando && tela.editando.possiveisDuplicatas || []
                            visible: parecidos.length > 0 && !tela.soSair
                            text: visible ? "Confira com o gerente se é a mesma pessoa que " +
                                  parecidos.map(u=>u.nome + (u.gerente ? " (gerente)" : " (caixa)")).join(", ") +
                                  ". Os cadastros continuam separados até a conferência." : ""
                            Layout.fillWidth: true
                        }
                        Botao {
                            objectName: "juntarUsuarios"
                            visible: avisoDuplicatas.visible && !tela.cargoPendente
                            text: "Juntar cadastros"
                            tipo: "secundario"
                            onClicked: juncao.abrir(tela.editando, avisoDuplicatas.parecidos)
                        }
                        // 010 (T021, P2; desenho A §5.5, PD1): quantos gerentes ainda dá para criar. Com 0, o texto do núcleo
                        // com o porquê (`acao::pode_criar`: sem vagas, sem mudanças ou a loja no limite de contas).
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso { visible: tela.podeCriar === 0 }
                            objectName: "notaPodeCriar"
                            visible: tela.cabeTornarGerente && typeof tela.podeCriar === "number"
                            text: tela.podeCriar === 0
                                  ? (tela.motivoSemCriar || "Você não pode criar mais gerentes agora.")
                                  : tela.podeCriar === 1 ? "Você ainda pode criar 1 gerente."
                                                         : "Você ainda pode criar " + tela.podeCriar + " gerentes."
                            Layout.fillWidth: true
                        }
                        Nota {
                            readonly property bool ehAviso: true
                            ProtecaoAviso {}
                            objectName: "notaUltimaMudanca"
                            visible: virarGerente.checked && tela.mudancasRestantes === 1
                            text: "Esta é a última mudança desta conta. Depois dela, não dará mais para trocar a senha nem criar gerentes com ela, mas a conta continua entrando normalmente."
                            Layout.fillWidth: true
                        }
                        Nota {
                            visible: virarGerente.checked
                            // T021 (parecer 40, B-6): a recomendação da senha de gerente, como na boas-vindas e em "Minha senha".
                            // Curta: a ficha é estreita, e uma nota longa empurra os campos para fora da vista.
                            text: "A pessoa cria aqui a senha de gerente dela (recomendamos uma frase curta). Para confirmar, "
                                  + "você digita a sua senha de gerente no último campo."
                            Layout.fillWidth: true
                        }
                        // 010 (T018; B-8): a senha de um gerente da Beta não se troca pelo cadastro (o núcleo recusa). Os campos
                        // saem, e a nota diz onde trocar: a própria, em "Minha senha"; a de outro gerente, só ele.
                        Nota {
                            objectName: "notaSenhaDoGerente"
                            visible: tela.gerenteDaBeta
                            text: tela.editando && tela.editando.voce
                                  ? "Para trocar a sua senha, use 'Minha senha' em Configurações, na aba Loja."
                                  : "Para trocar a própria senha, o gerente usa 'Minha senha'. Se perdeu também o código, outro gerente pode ajudar a recuperar o acesso."
                            Layout.fillWidth: true
                        }
                        Rotulo {
                            visible: !tela.semCamposDeSenha
                            text: virarGerente.checked ? "Senha de gerente dela"
                                  : tela.editando ? "Trocar a senha (deixe em branco para manter)" : "Senha"
                            wrapMode: Text.WordWrap
                            elide: Text.ElideNone
                            Layout.fillWidth: true
                            Layout.topMargin: Tema.e1
                        }
                        Linha {
                            Layout.fillWidth: true
                            visible: !tela.semCamposDeSenha
                            Campo {
                                id: senha
                                visible: !tela.semCamposDeSenha
                                senha: true
                                // M-28 (010, T013): o mínimo de gerente é 4, como o de operador.
                                dica: virarGerente.checked ? "Senha de gerente (pelo menos 4 caracteres)"
                                      : tela.editando
                                      ? (tela.editando.gerente ? "Nova senha (pelo menos 4 caracteres)" : "Nova senha")
                                      : "Pelo menos 4 caracteres"
                                maximo: 256
                                Layout.fillWidth: true
                                onConfirmado: senha2.focar()
                            }
                            Campo {
                                id: senha2
                                objectName: "repitaASenha"
                                visible: !tela.semCamposDeSenha
                                senha: true
                                dica: "Repita a senha"
                                maximo: 256
                                Layout.fillWidth: true
                                onConfirmado: {
                                    if (!virarGerente.checked) {
                                        tela.salvar()
                                        return
                                    }
                                    senhaGerente.focar()
                                    tela.mostrarNaFicha(senhaGerente)
                                }
                            }
                        }
                        Campo {
                            id: senhaGerente
                            objectName: "senhaDoGerenteQuePromove"
                            visible: virarGerente.checked
                            senha: true
                            rotulo: "Senha de um gerente (para confirmar)"
                            maximo: 256
                            Layout.fillWidth: true
                            onConfirmado: tela.salvar()
                            // Parecer 83, B-N1: o campo ganha lugar no layout depois da marca; a rolagem segue o lugar dele (com a
                            // ficha já no limite da janela, a altura dela não muda e só a posição do campo avisa).
                            onYChanged: if (tela.rolarAteConfirmacao) tela.mostrarNaFicha(senhaGerente)
                            onHeightChanged: if (tela.rolarAteConfirmacao) tela.mostrarNaFicha(senhaGerente)
                        }
                    }
                }
                SuperficieCartao {
                    id: peDaFicha
                    objectName: "peDaFicha"
                    width: parent.width
                    // 016 T011 (revisão 16): o cartão termina Tema.margem antes da borda, como as listas.
                    y: colunaDaFicha.lugarDoPe
                    radius: Tema.raioCartao
                    height: barraDaFicha.implicitHeight + Tema.e3 * 2
                    RowLayout {
                        id: barraDaFicha
                        x: Tema.estreito ? Tema.e4 : Tema.e6
                        y: Tema.e3
                        width: parent.width - 2 * x
                        spacing: Tema.e2
                        Nota {
                            Layout.fillWidth: true
                            text: tela.estadoDaCopia || "A alteração fica no histórico."
                            color: tela.rascunhoFalhou ? Tema.erro : Tema.tintaSuaveNo(palette.window)
                        }
                        Botao {
                            text: "Salvar"
                            enabled: !tela.cargoPendente && !tela.gravando
                            icone: "check"
                            atalho: "F2"
                            onClicked: tela.salvar()
                        }
                    }
                }
            }
        }
    }

    Component.onCompleted: {
        if (!soSair) carregar()
        abrirPessoaIndicada()
    }
    function abrirPessoaIndicada() {
        if (soSair) {
            sairDaConta.forceActiveFocus()
            return
        }
        const pessoa = pessoaParaAbrir !== "" ? usuarios.find(u => u.id === pessoaParaAbrir) : undefined
        const eu = usuarios.find(u => u.voce)
        if (pessoa) {
            editar(pessoa)
            // O que falta nela é a senha.
            if (pessoa.semSenha)
                Qt.callLater(senha.focar)
        } else if (eu && !comecarNovo) {
            verPessoa(eu)
            mostrarFicha = false
        } else {
            novo()
            mostrarFicha = comecarNovo
        }
    }
    StackView.onActivated: {
        if (ServicosDaTela.retornandoDeF11) return
        if (soSair) sairDaConta.forceActiveFocus()
        else if (colunaDaFicha.visible) nome.focar()
        else Qt.callLater(() => {
            if (!lista.visible) return
            const i = usuarios.findIndex(u => u.id === alvoUsuario)
            lista.irParaLinha(Math.max(0,i))
            lista.forceActiveFocus()
        })
    }
}
