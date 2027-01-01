import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Window
import QtQuick.Layouts
import rustinho

// Janela principal: controla qual tela aparece (pilha de telas).
ApplicationWindow {
    // T-02 (QT-1b / 0.9.19-dev.1): a confirmação de entrega ao núcleo só acontece depois que
    // o quadro que já sincronizou o estado pós-gravação (`afterSynchronizing`) é efetivamente
    // exibido (`frameSwapped`). Um `frameSwapped` de um quadro sincronizado antes da gravação
    // não confirma prematuramente; se uma gravação chegou depois, pede o próximo quadro.
    property bool _entregaSincronizadaNoQuadro: false
    onAfterSynchronizing: {
        if (Api._entregaPendente)
            _entregaSincronizadaNoQuadro = true
    }
    onFrameSwapped: {
        if (_entregaSincronizadaNoQuadro) {
            _entregaSincronizadaNoQuadro = false
            Api.confirmarEntrega()
        } else if (Api._entregaPendente) {
            janela.update()
        }
    }

    // @prova janela
    id: janela
    width: 1280
    height: 760
    minimumWidth: 340
    minimumHeight: 480
    visible: true
    onWidthChanged: Tema.largura = width
    onHeightChanged: Tema.altura = height
    // O Qt acrescenta " — Rustinho" sozinho (nome do programa).
    title: estado.loja || ""
    color: Tema.fundo
    background: PapelDeParede {
        id: papelDeParede
        objectName: "papelDeParede"
        comFigura: pilha.currentItem !== null && pilha.currentItem.objectName === "telaInicio"
    }
    font.family: Tema.texto
    font.pixelSize: 15

    // Cores fixas: o Rustinho fica igual mesmo com o tema escuro do KDE.
    palette.window: Tema.fundo
    palette.windowText: Tema.tinta
    palette.base: Tema.campo
    palette.alternateBase: Tema.pergaminho
    palette.text: Tema.tinta
    palette.button: Tema.botao
    palette.buttonText: Tema.tinta
    palette.brightText: Tema.claro
    palette.highlight: Tema.acao
    palette.highlightedText: Tema.sobreAcao
    palette.placeholderText: Tema.dica
    palette.toolTipBase: Tema.tinta
    palette.toolTipText: Tema.claro
    palette.light: Tema.papel
    palette.midlight: Tema.pergaminho
    palette.mid: Tema.bordaCartao
    palette.dark: Tema.bordaCartao
    palette.shadow: Tema.tinta
    palette.link: Tema.azulEscuro

    property var estado: ({})
    property string erroGeral: ""

    // Telas que já funcionam nesta etapa.
    readonly property var telas: ({
        "vender": ["TelaVender", {}],
        "orcamentos": ["TelaOrcamentos", {}],
        "caixa": ["TelaCaixa", {}],
        "trocas": ["TelaTrocas", {}],
        "oficina": ["TelaOrdens", {}],
        "receber": ["TelaReceber", {}],
        "financeiro": ["TelaFinanceiro", {}],
        "pecas": ["TelaPecas", {}],
        "clientes": ["TelaPessoas", { papel: "cliente" }],
        "fornecedores": ["TelaPessoas", { papel: "fornecedor" }],
        "compras": ["TelaCompras", {}],
        "estoque": ["TelaEstoque", {}],
        // A conferência fiscal fica em Configurações › Fiscal (0.9.15).
        "fiscal": ["TelaConfiguracoes", { secao: "fiscal" }],
        "painel": ["TelaPainel", {}],
        "usuarios": ["TelaUsuarios", {}],
        "configuracoes": ["TelaConfiguracoes", {}]
    })

    function atualizarEstado() {
        const r = Api.chamar("estado")
        if (r.ok) {
            estado = r.dados
            Tema.tema = Tema.normalizar(r.dados.tema || (r.dados.escuro ? "dely_noite" : "dely"))
            // 0.9.19-dev.1 (P6 / MG-8 / MG-D1): preferência de movimento reduzido (aparelho + OS).
            Tema.modoMovimento = r.dados.movimentoReduzido || "sistema"
            Tema.movimentoReduzidoSistema = Sistema.movimento_reduzido_sistema()
                || (textosDaTela && Qt.application.arguments.indexOf("--movimento-reduzido-sistema") >= 0)
            erroGeral = ""
        } else {
            erroGeral = r.erro
        }
        return r.ok
    }

    function abrir(tela, propriedades, desistiu) {
        // Telas do gerente: pede a senha dele se quem está usando é caixa.
        const acao = ({ TelaFinanceiro: "financeiro", TelaUsuarios: "usuarios", TelaConfiguracoes: "configuracoes" })[tela]
        const empurrar = () => entrando(() => pilha.push(Qt.resolvedUrl(tela + ".qml"), propriedades || {}))
        const secao = (propriedades || {}).secao || ""
        // Decisão 1 do proprietário (25/11/2026): Usuários abre sem a senha para quem não é gerente, só com o "Sair".
        if (tela === "TelaUsuarios" && !podeGerente(acao, true))
            entrando(() => pilha.push(Qt.resolvedUrl(tela + ".qml"), Object.assign({ soSair: true }, propriedades || {})))
        // Dono, 29/12/2026: Impressão, Aparência, Corretor, Laya e Sobre não pedem o gerente. Sem a senha, Configurações abre
        // só com essas abas (`abasLivres` da tela).
        else if (tela === "TelaConfiguracoes" && ["", "impressao", "aparencia", "corretor", "laya", "sobre"].includes(secao)
                 && !podeGerente(acao, true))
            entrando(() => pilha.push(Qt.resolvedUrl(tela + ".qml"),
                                      Object.assign({}, propriedades, { semGerente: true, secao: secao || "impressao" })))
        // Estas partes pedem as três permissões (`entrarSimultaneidade` da tela). Pedidas já aqui, a senha é digitada uma vez só.
        else if (tela === "TelaConfiguracoes" && ["historico", "caixas", "backup"].includes(secao))
            comGerenteVarias(["configuracoes", "backup", "simultaneidade"], "Simultaneidade", empurrar, desistiu)
        else if (acao)
            comGerente(acao, empurrar, desistiu)
        else
            empurrar()
    }

    // 016, revisão 24 (A3): enquanto uma tela entra na pilha (o Component.onCompleted dela roda dentro do push), o
    // StackView recusa o pop ("cannot pop while already in the process of completing a push"). A tela que não consegue
    // abrir o que pediram (a venda, a pessoa ou a OS não existe mais) avisa o erro e volta: sem isto, ficava aberta e
    // vazia. Então o voltar() desse instante só marca o pedido, e a volta acontece logo depois do push. Durante o push,
    // o currentItem ainda é a tela de baixo: guardar "quem sai" ali apontaria para ela (nuc29).
    property bool telaEntrando: false
    property bool voltarDepoisDeEntrar: false
    function entrando(f) {
        // Revisão 25 (achado 2): um entrando dentro de outro (um abrir no onCompleted) não apaga o estado do de fora.
        if (telaEntrando) {
            f()
            return
        }
        telaEntrando = true
        voltarDepoisDeEntrar = false
        try {
            f()
        } finally {
            telaEntrando = false
        }
        if (voltarDepoisDeEntrar) {
            voltarDepoisDeEntrar = false
            // O erro avisado no onCompleted ainda não tem dono (Aviso.exibir o marca por Qt.callLater): ele fica na
            // tela de chegada, como no gesto avisar(erro) + voltar().
            voltar()
        }
    }

    function voltar() {
        if (telaEntrando) {
            voltarDepoisDeEntrar = true
            return
        }
        if (pilha.depth <= 1)
            return
        pilha.pop()
    }

    // V-3 (0.9.18): a seta de retorno (Cabecalho) e o Esc (e o "voltar" do
    // Android) vêm por aqui, pelo mesmo caminho: a tela de cima decide com
    // aoEsc(daSeta), se tiver (pergunta antes de descartar, limpa a busca...);
    // senão, volta. daSeta = true quando veio da seta.
    function retornar(daSeta) {
        const tela = pilha.currentItem
        if (tela && typeof tela.aoEsc === "function")
            tela.aoEsc(daSeta === true)
        else
            voltar()
    }
    // D-V3, decidida pelo dono na correção definitiva do botão de retorno
    // (07/11/2026): o Esc faz exatamente o mesmo que a seta. Com a busca
    // preenchida, o Esc também volta direto (antes ele limpava a busca
    // primeiro). true = o Esc limpa a busca antes de voltar. As telas
    // perguntam por esta função; a regra fica só aqui.
    readonly property bool escLimpaBuscaAntes: false
    function limparBuscaAntes(daSeta) {
        return daSeta !== true && escLimpaBuscaAntes
    }

    // Troca a tela de cima por outra (subpílulas das pílulas unidas:
    // Vender / Receber e Estoque / Fornecedores). A seta continua voltando
    // para onde ia antes.
    function substituir(tela, propriedades) {
        entrando(() => pilha.replace(Qt.resolvedUrl(tela + ".qml"), propriedades || {}, StackView.Immediate))
    }

    function inicio() {
        largarGuia()
        resolverAli.close()
        encerrarValidacaoProgressiva()
        pilhaSuspensaoF11 = []
        movimento.cancelar(true)
        fimDaGuia = null
        guia.encerrar(true)
        pilha.pop(null)
    }

    Component { id: destinoNeutro; Item { objectName: "destinoNeutro" } }
    function guardarJanelinhas() {
        // O troco inicial fica na própria tela do caixa.
        let guardou = pilha.currentItem?.guardaDoPainel?.gravarCampos(false) !== false
        for (const p of janelinhasAbertas.slice()) {
            if (p && p.visible && p.guardaDoPainel && !p.guardaDoPainel.gravarCampos(false))
                guardou = false
        }
        return guardou
    }
    function trocarPara(tela, propriedades) {
        if (!guardarJanelinhas())
            return false
        const c = Qt.createComponent(Qt.resolvedUrl(tela + ".qml"), Component.PreferSynchronous)
        largarGuia()
        encerrarValidacaoProgressiva()
        pilhaSuspensaoF11 = []
        movimento.cancelar(true)
        // BUG-20261118-SJ7F (casos 7j e 7k): a guia que acabou de terminar deixa a frase ("Pronto. …") e a luz no botão, e o
        // destaque leve de uma notificação dura 6 s. A pilha inteira vai ser trocada (sessão encerrada, trocar de usuário,
        // backup restaurado): a tela de origem sai, e nada disso vai junto para a tela seguinte.
        fimDaGuia = null
        guia.encerrar(true)
        fecharJanelinhas()
        const instalar = (comp, props) => pilha.depth
            ? pilha.replace(null, comp, props, StackView.Immediate)
            : pilha.push(comp, props, StackView.Immediate)
        let item = null
        try {
            if (c.status === Component.Ready)
                item = instalar(c, propriedades || {})
        } catch (e) {}
        if (!item || pilha.currentItem !== item || pilha.depth !== 1) {
            pilha.enabled = false
            pilha.visible = false
            instalar(destinoNeutro, {})
            erroGeral = "Não foi possível abrir a próxima tela. Tente novamente."
            return false
        }
        pilha.enabled = true
        pilha.visible = true
        if (erroGeral === "Não foi possível abrir a próxima tela. Tente novamente.")
            erroGeral = ""
        return true
    }

    // T081 (nada se perde): os ids dos rascunhos que estavam em andamento quando o Rustinho fechou sem querer, e se a
    // queda desta entrada já foi conferida no núcleo (o aviso aparece uma vez só).
    property var rascunhosDaQueda: []
    property bool quedaConferida: false
    // A sessão acabou sozinha com "Continuar de onde parou?" ainda sem resposta: {quem, rascunhos}. O núcleo só avisa a
    // queda uma vez; a pergunta volta quando a mesma pessoa entrar.
    property var quedaSemResposta: null

    function registrarQueda(ids) {
        quedaConferida = true
        rascunhosDaQueda = ids
        return true
    }

    function limparAvisoQueda() {
        rascunhosDaQueda = []
    }

    property var versoesAvisadas: ({})
    readonly property CopiasDeTrabalho copiasDeTrabalho: CopiasDeTrabalho {
        executar: (comando, dados) => Api.executarDireto(comando, dados)
        lembrar: item => Api.lembrarResumo(item, true)
    }
    function preservarCopiaDeTrabalho(dados) {
        return copiasDeTrabalho.preservar(dados)
    }
    Connections {
        target: Api
        function onTrabalhoMudou(mensagem) { janela.avisar(mensagem, "erro") }
    }
    function avisarVersoesConcorrentes(meus) {
        for (const item of (meus || [])) {
            if (!item.titulo.startsWith("Outra versão · ") || versoesAvisadas[item.id])
                continue
            versoesAvisadas[item.id] = true
            avisar("Há outra versão do seu rascunho. Ela foi guardada para você conferir em Rascunhos.", "info")
        }
    }

    // Depois de entrar (ou de configurar pela primeira vez).
    // `dados`: a resposta da entrada (017: os recados da saída só vêm nela).
    function entrou(dados) {
        // T081: o aviso da queda é de cada entrada; fica aqui, e não na tela inicial, porque ela pode ser criada de novo.
        rascunhosDaQueda = []
        quedaConferida = false
        versoesAvisadas = ({})
        copiasDeTrabalho.limpar()
        Tema.oculto = true
        atualizarEstado()
        if (quedaSemResposta !== null && estado.usuario && estado.usuario.id === quedaSemResposta.quem) {
            registrarQueda(quedaSemResposta.rascunhos)
            quedaSemResposta = null
        }
        trocarPara("TelaInicio")
        // O cartão vem antes dos outros recados. Se a entrada mudar, não consulte o da próxima pessoa.
        if (dados?.codigoPendente !== false) {
            const id = estado.usuario?.id
            Qt.callLater(() => {
                if (id && id === estado.usuario?.id && estado.usuario.gerente)
                    mostrarCodigoDeRecuperacao()
            })
        }
        saidas.depoisDeEntrar(dados)
        // Para testes: rustinho --textos-da-tela --abrir TelaPecas.
        // (No Android, os do teste vêm em "argumentosExtras", de main.cpp.)
        const extras = typeof argumentosExtras !== "undefined" ? argumentosExtras : []
        const args = Qt.application.arguments.concat(extras)
        // A abertura direta é só para os testes. No computador, vale junto do
        // modo de captura (--textos-da-tela); no Android, pelo "extra" do
        // android/testar.sh, que main.cpp já filtra (só "--abrir Tela..." e
        // "--camera"). A entrada comum sempre permanece em Início.
        const i = (args.indexOf("--textos-da-tela") >= 0 || extras.indexOf("--abrir") >= 0)
                  ? args.indexOf("--abrir") : -1
        // Só nomes de tela de verdade; dados quebrados são ignorados (C-13).
        if (i >= 0 && i + 1 < args.length && /^Tela[A-Za-z]{1,40}$/.test(args[i + 1])) {
            const j = args.indexOf("--props")
            let props = {}
            try {
                if (j >= 0 && j + 1 < args.length)
                    props = JSON.parse(args[j + 1])
            } catch (e) {
                props = {}
            }
            abrir(args[i + 1], props !== null && typeof props === "object" && !Array.isArray(props) ? props : {})
        }
        if (args.indexOf("--camera") >= 0)
            Qt.callLater(() => lerCodigo(c => avisar("Código lido: " + c, "ok")))
    }

    // Revisão 11, 3.2: uma falha que não passa não prende a pessoa. Ela fica sabendo o que se perde e escolhe.
    // Quando a própria tela já abriu a sua pergunta ao tentar guardar (o carrinho que mudou em outro caixa, com a
    // edição guardada como outra versão), é ela que conduz: a pergunta geral não cobre a dela.
    function guardarAntesDeSair(texto, textoBotao, seguirSemGuardar, falhaNaConferencia) {
        const perguntaAntes = dialogo.visible
        if (guardarRascunhosDaPilha() && falhaNaConferencia !== true)
            return true
        if (!perguntaAntes && dialogo.visible)
            return false
        confirmar("Alterações não guardadas", texto, textoBotao, seguirSemGuardar, "perigo")
        return false
    }

    function trocarUsuario(aceitouPerda) {
        if (aceitouPerda !== true
                && !guardarAntesDeSair("Parte do preenchimento não pôde ser guardada e será perdida ao trocar de usuário.",
                                       "Trocar sem guardar", () => janela.trocarUsuario(true)))
            return
        Tema.oculto = true
        const saida = Api.chamar("sair")
        if (!saida.ok) {
            avisar(saida.erro || "Não foi possível sair agora. Tente de novo.", "erro")
            return
        }
        atualizarEstado()
        trocarPara("TelaEntrar")
    }

    // REC-1 (ES-5 7a): antes de encerrar a sessão por troca de usuário ou fechamento
    // da janela, garante que qualquer tela com edição pendente na pilha persista o seu
    // retrato mais recente em `trabalho`.
    function guardarRascunhosDaPilha() {
        let guardou = guardarJanelinhas()
        for (let i = 0; i < pilha.depth; i++) {
            const item = pilha.get(i, StackView.DontLoad)
            if (item && typeof item.guardarRascunhoAgora === "function") {
                try {
                    item.guardarRascunhoAgora()
                    if (item.rascunhoFalhou === true || item.mudancaPendente === true
                            || item.painelSemRetrato === true)
                        guardou = false
                } catch (e) {
                    console.warn("Rustinho: falha ao guardar rascunho da tela: " + e)
                    guardou = false
                }
            }
        }
        return guardou
    }

    // T023 (parecer 122 M-4): só conta como rascunho guardado a tela que sabe guardar (guardarRascunhoAgora). A de cima
    // primeiro: o nome dela vai na pergunta de fechar (122 B-5).
    function telaComRascunhoNaPilha() {
        for (let i = pilha.depth - 1; i >= 0; i--) {
            const item = pilha.get(i, StackView.DontLoad)
            if (!item || typeof item.guardarRascunhoAgora !== "function")
                continue
            if (item.alterado === true && item.travada !== true)
                return item
            if (Array.isArray(item.carrinho) && item.carrinho.length > 0 && item.igualAOrigem !== true)
                return item
            try {
                if (typeof item.temRascunhoSignificativo === "function"
                        && item.temRascunhoSignificativo())
                    return item
            } catch (e) {
                // Revisão 12, §4: undefined distingue a falha de conferência da ausência de rascunho.
                console.warn("Rustinho: não foi possível conferir o rascunho da tela")
                return undefined
            }
            if (typeof item.rascunhoId === "string" && item.rascunhoId !== "" && item.rascunho === true && item.alterado !== false)
                return item
        }
        return null
    }
    // Uma tela que não guarda rascunho (as Configurações) com mudança ainda não salva: ao fechar, a mudança se perde.
    function temMudancaSemSalvarNaPilha() {
        for (let i = 0; i < pilha.depth; i++) {
            const item = pilha.get(i, StackView.DontLoad)
            if (item && typeof item.guardarRascunhoAgora !== "function" && item.alterado === true && item.travada !== true)
                return true
        }
        return false
    }
    // T023 (parecer 122 M-1): com uma operação demorada rodando, o núcleo está ocupado e não responde à pergunta de
    // fechar; a tela monta a pergunta sozinha, com a frase de cada operação (as mesmas do núcleo, sem nome interno).
    function fechamentoComOperacaoRodando(comando) {
        const r = { emAndamento: true, titulo: "Há uma operação em andamento",
                    explicacao: "Uma operação ainda não terminou. Você pode esperar terminar ou fechar o Rustinho agora (o trabalho já guardado continua preservado).",
                    textoSair: "Fechar agora" }
        if (comando === "importar_previa") {
            r.titulo = "O Rustinho está lendo os arquivos"
            r.explicacao = "Os arquivos escolhidos ainda estão sendo lidos. Dá para fechar com segurança: nada foi cadastrado ainda."
            r.textoSair = "Parar a leitura e sair"
        } else if (comando === "compra_importar" || comando === "importar_cadastros") {
            r.titulo = "Uma importação de arquivos está em andamento"
            r.explicacao = "O Rustinho está importando os arquivos escolhidos. Dá para cancelar e fechar com segurança: as notas já confirmadas ficam guardadas e as restantes podem ser importadas depois, sem duplicar nada."
            r.textoSair = "Cancelar importação e sair"
        } else if (comando === "backup_restaurar" || comando === "inicio_restaurar") {
            r.titulo = "A restauração do backup está em andamento"
            r.explicacao = "O Rustinho está trocando os dados da loja pela cópia do backup. Essa etapa precisa terminar; se o programa for fechado agora, a restauração termina sozinha na próxima vez que o Rustinho abrir (nada fica misturado)."
            r.textoSair = "Sair mesmo assim"
        } else if (comando.indexOf("backup") === 0) {
            r.titulo = "Um backup está sendo gravado"
            r.explicacao = "O Rustinho está gerando uma cópia de segurança dos dados da loja. Você pode esperar alguns segundos até terminar ou cancelar a cópia agora (os dados da loja e os backups anteriores continuam intactos)."
            r.textoSair = "Cancelar backup e sair"
        } else if (["entrar", "gerente_liberar", "compra_conferir_autorizacao", "fiscal_ligar", "fiscal_ambiente_trocar"].indexOf(comando) >= 0) {
            r.explicacao = "A conferência da senha ainda não terminou. Você pode esperar terminar ou fechar o Rustinho agora (o trabalho já guardado continua preservado)."
        }
        return r
    }

    // 7b / G9 / B1: ao sair com Esc/seta de uma tela aberta sobre trabalho de usuário desativado,
    // permite voltar mantendo o trabalho guardado no Início (para conferência sem obrigar descarte).
    // `perda` (opcional): o que se perde, quando não são todas as alterações da tela.
    function confirmarSaidaTrabalhoDesativado(descricao, aoVoltar, alterado, perda) {
        if (alterado === true) {
            confirmarComManter(
                "Voltar sem guardar as alterações?",
                "O trabalho original continuará guardado nos Rascunhos. "
                + (perda || "As alterações que você fez nesta tela serão perdidas."),
                "Descartar alterações e voltar",
                aoVoltar,
                "perigo",
                "Ficar nesta tela")
            return
        }
        confirmar(
            "Manter trabalho guardado e voltar?",
            "O trabalho" + (descricao ? " (“" + descricao + "”)" : "")
            + " deixado pelo usuário desativado continua na lista do Início para concluir depois ou usar “Descartar como gerente”.",
            "Manter e voltar",
            () => {
                if (aoVoltar)
                    aoVoltar()
            },
            "principal"
        )
    }

    // 7b / G9: descarte explícito pelo gerente de trabalho deixado por usuário desativado
    // (exige motivo obrigatório >= 3 letras e senha do gerente, auditando `trabalho.gerente_descartar`).
    function descartarTrabalhoDesativado(trabalhoId, descricao, depois, baixaConcluida) {
        // Se a OS já foi cancelada ou excluída, atualize a ficha mesmo que
        // o gerente prefira conservar a cópia para outra conferência.
        const origem = pilha.currentItem
        const usuario = estado.usuario?.id
        let descartado = false
        perguntaDescartarDesativado.aoFechar = baixaConcluida && depois ? () => {
            if (origem !== pilha.currentItem || usuario !== estado.usuario?.id)
                return
            depois()
            if (!descartado)
                janela.avisar("A cópia da ordem de serviço ficou em Rascunhos.")
        } : null
        perguntaDescartarDesativado.aoTerminar = baixaConcluida ? null : (depois || null)
        perguntaDescartarDesativado.perguntar(
            "Descartar trabalho de usuário desativado?",
            "Este trabalho" + (descricao ? " (“" + descricao + "”)" : "")
            + " foi deixado por um usuário desativado. Informe o motivo do descarte para registro no histórico.",
            "Descartar trabalho",
            (m, pronto) => janela.chamarGerente("trabalho_gerente_descartar", { id: trabalhoId, motivo: m }, r => {
                // A pergunta pode emitir closed antes de feito.
                descartado = r.ok
                pronto(r)
            }),
            "Motivo do descarte",
            "perigo"
        )
    }

    // REC-1 / REC-2 (7b): abre a tela correspondente ao trabalho guardado, sempre como
    // rascunho (nunca conclui operação comercial nem grava cadastro sozinho).
    function abrirTelaDoTrabalho(aberto, trabalhoDesativadoId) {
        if (!aberto || !aberto.resumo)
            return
        const res = aberto.resumo
        // Revisão 11, 3.1: a versão preservada de outro caixa é reconhecida pela identidade (núcleo), não pelo título.
        if (res.jaConcluida && (!res.versaoPreservada || res.tipo === "janelinha")) {
            confirmar(
                res.alvoId === "encomenda_criar" ? "Esta encomenda já foi anotada." : "Operação já concluída",
                "Esta operação já tinha sido confirmada e gravada antes da interrupção"
                + (res.resumoConcluida ? " (" + res.resumoConcluida + ")" : "")
                + ". O Rustinho não repete a gravação. Deseja retirar este item da lista de trabalhos guardados?",
                "Retirar da lista",
                () => {
                    if (trabalhoDesativadoId)
                        chamarGerente("trabalho_gerente_concluir", { id: res.id, motivo: "Operação já constava como concluída" }, () => {
                            if (pilha.currentItem && typeof pilha.currentItem.carregar === "function")
                                pilha.currentItem.carregar()
                        })
                    else {
                        const pedido = { id: res.id }
                        if (res.resumoSha256)
                            pedido.resumoEsperado = res.resumoSha256
                        const retirado = Api.chamar("trabalho_concluir", pedido)
                        if (!retirado.ok) {
                            avisar(retirado.erro, "erro")
                            return
                        }
                        if (pilha.currentItem && typeof pilha.currentItem.carregar === "function")
                            pilha.currentItem.carregar()
                    }
                },
                "principal"
            )
            return
        }
        if (res.situacao === "sem_conserto" || res.formatoIncompativel) {
            avisar("Não deu para abrir este rascunho. Ele continua guardado. Avise o suporte.", "erro")
            return
        }
        if (res.jaConcluida && res.versaoPreservada)
            avisar("Esta operação já foi concluída. Você pode conferir o que foi guardado; uma nova confirmação será recusada.", "info")
        // T081 F3: aberta pelos Rascunhos, a ficha volta para lá ao ser salva.
        const vemDosRascunhos = !!(pilha.currentItem && pilha.currentItem.objectName === "telaRascunhos")
        // A fila tem recuperação própria por pessoa e computador.
        if (res.tipo === "importacao" && res.alvoId === "compras") {
            if (trabalhoDesativadoId || res.conflitoOrigem || res.versaoPreservada) {
                avisar("Os arquivos desta fila continuam guardados com a pessoa e o caixa de origem.", "info")
                return
            }
            abrir("TelaCompras")
            return
        }
        const id = aberto.estado?.id || ""
        const janelinhas = {
            dre_meta_salvar: ["TelaPainel", { secao: "dre" }],
            categoria_salvar: ["TelaFinanceiro", { secao: "pagar", comDestino: true }],
            caixa_abrir: ["TelaCaixa", {}],
            caixa_movimentar: ["TelaCaixa", {}],
            venda_cancelar: ["TelaVenda", { vendaId: id }],
            compra_estornar: ["TelaCompra", { compraId: id }],
            recebimento_estornar: ["TelaReceber", { clienteInicial: aberto.estado?.clienteId, comDestino: true }],
            conta_cancelar: ["TelaReceber", { clienteInicial: aberto.estado?.clienteId, comDestino: true }],
            pagamento_estornar: ["TelaFinanceiro", { secao: "pagar", comDestino: true }],
            pagar_cancelar: ["TelaFinanceiro", { secao: "pagar", comDestino: true }],
            pagar_alterar: ["TelaFinanceiro", { secao: "pagar", comDestino: true }],
            movimento_estornar: ["TelaFinanceiro", { secao: "contas", comDestino: true }],
            movimento_lancar: ["TelaFinanceiro", { secao: "contas", comDestino: true }],
            transferir: ["TelaFinanceiro", { secao: "contas", comDestino: true }],
            conta_loja_salvar: ["TelaFinanceiro", { secao: "contas", comDestino: true }],
            pagar_lancar: ["TelaFinanceiro", { secao: "pagar", comDestino: true }],
            cheque_repassar: ["TelaFinanceiro", { secao: "cheques", comDestino: true }],
            cheque_devolver: ["TelaFinanceiro", { secao: "cheques", comDestino: true }],
            encomenda_criar: ["TelaEstoque", { secao: "encomendas", comDestino: true }],
            encomenda_cancelar: ["TelaEstoque", { secao: "encomendas", comDestino: true }],
            devolucao_desfazer: ["TelaTrocas", { secao: "feitas" }],
            os_cancelar: ["TelaOrdem", { osId: id }]
        }
        const mapaTelas = {
            peca: ["TelaPeca", { produtoId: res.alvoId || "", voltarAoConcluir: vemDosRascunhos }],
            pessoa: ["TelaPessoa", { pessoaId: res.alvoId || "", voltarAoConcluir: vemDosRascunhos }],
            venda: ["TelaVender", {}],
            receber: ["TelaReceber", { clienteInicial: res.alvoId || "" }],
            os: ["TelaOrdem", { osId: res.alvoId || "" }],
            compra: ["TelaCompra", { compraId: res.alvoId || "" }],
            // T081 F1, item 2 (dono, 09/12): a devolução, a lista de etiquetas e a contagem do fechamento do caixa.
            devolucao: ["TelaDevolucao", { vendaId: res.alvoId || "" }],
            etiquetas: ["TelaEtiquetas", {}],
            caixa: ["TelaCaixa", {}],
            // 016 T038 (R1.28, T2-12, M-90b): o trabalho do assistente de pendências de identificação volta onde parou.
            pendencias_xml: ["TelaPendenciasXml", {}],
            janelinha: janelinhas[res.alvoId],
            // 024 T118: a importação de cadastros volta aberta na tela de onde saiu. A que espera em Compras é outra (T006).
            importacao: res.alvoId === "compras" ? null
                        : telas[aberto.estado && ["clientes", "fornecedores"].includes(aberto.estado.origem) ? aberto.estado.origem : "pecas"]
        }
        let destino = mapaTelas[res.tipo]
        if (!destino && res.tipo === "guia" && aberto.estado && typeof aberto.estado.tela === "string"
                && /^Tela[A-Za-z]{1,40}$/.test(aberto.estado.tela)) {
            const propsGuia = aberto.estado.props && typeof aberto.estado.props === "object" ? aberto.estado.props : {}
            destino = [aberto.estado.tela, propsGuia]
        }
        if (!destino) {
            // 010 (T024b, A14): o tipo vai ao registro; a tela diz o que fazer.
            console.warn("Rustinho: rascunho de tipo desconhecido: " + res.tipo)
            avisar("Não deu para abrir este rascunho. Avise o suporte.", "erro")
            return
        }
        // A anotação tem identidade própria. Não a confundir com o rascunho da ficha por baixo.
        const anotacao = res.tipo === "janelinha" && !["dre_meta_salvar", "categoria_salvar"].includes(res.alvoId)
        const props = Object.assign({}, destino[1], anotacao ? {
            anotacao: Object.assign({}, aberto, {outroId: trabalhoDesativadoId || ""})
        } : {
            rascunhoRecuperado: aberto,
            trabalhoDesativadoId: trabalhoDesativadoId || ""
        })
        if (res.tipo === "janelinha" && res.alvoId === "dre_meta_salvar")
            comGerente("resultados", () => abrir(destino[0], props))
        else
            abrir(destino[0], props)
        if (res.usouVersaoAnterior)
            avisar("A última gravação estava incompleta; o Rustinho restaurou a versão anterior íntegra do rascunho.", "info")
        // T081 F5: a ficha de peça e a de pessoa, com a base no retrato, resolvem o cadastro mudado campo a campo
        // (o que mudou de um lado só fica sozinho; o que mudou nos dois a pessoa escolhe): sem o aviso vermelho.
        const resolveNaFicha = res.cadastroMudou === true && (res.tipo === "peca" || res.tipo === "pessoa")
                && !!aberto.estado && typeof aberto.estado.base === "object" && aberto.estado.base !== null
        if (res.conflitoBase && res.motivoConflito && !resolveNaFicha)
            avisar(res.motivoConflito, "erro")
    }

    function retomarTrabalho(item) {
        const r = Api.chamar("trabalho_abrir", { id: item.id })
        if (!r.ok) {
            avisar(r.erro, "erro")
            return
        }
        if (!r.dados) {
            avisar("Este rascunho já não está mais disponível.", "info")
            return
        }
        abrirTelaDoTrabalho(r.dados, "")
    }

    function retomarTrabalhoDesativado(item, motivo, depois) {
        chamarGerente("trabalho_gerente_abrir", { id: item.id, motivo: motivo || "Conferência pelo gerente" }, r => {
            if (depois)
                depois(r)
            if (!r.ok) {
                avisar(r.erro, "erro")
                return
            }
            abrirTelaDoTrabalho(r.dados, item.id)
        })
    }

    function abrirFuncao(item) {
        if (!item.disponivel) {
            avisar("A função " + item.titulo + " ainda não está pronta. Chega numa próxima versão.", "info")
            return
        }
        Api.chamar("menu_usar", { id: item.id })
        const t = telas[item.id]
        if (t)
            abrir(t[0], t[1])
    }

    // Funções que a loja deixou só para o gerente (D-09). Se quem está
    // usando é caixa:
    // - comGerente(acao, depois): abrir a tela da ação para CONSULTAR. A
    //   senha vale só para ler aquela tela, até sair dela;
    // - chamarGerente(comando, dados, depois): uma GRAVAÇÃO. Tenta; se o
    //   Rustinho pedir o gerente, pede a senha presa a este comando com estes
    //   dados e repete. depois(r) recebe a resposta final (também se desistir).
    readonly property var nomesDasAcoes: ({
        cancelar_venda: "Cancelar venda", estornar: "Estornar", ajustar_estoque: "Ajustar estoque",
        backup: "Backup", configuracoes: "Configurações da loja", usuarios: "Usuários",
        comissao: "Comissão", comissao_outros: "Consultar a comissão de outra pessoa",
        comissao_alterar: "Alterar o percentual de comissão",
        financeiro_comissoes: "Ver as comissões de outras pessoas no Financeiro",
        caixa_comissoes: "Ver as comissões de outras pessoas no Caixa",
        resultados_comissoes: "Ver as comissões de outras pessoas em Resultados",
        historico_comissoes: "Ver as comissões de outras pessoas no histórico",
        financeiro: "Financeiro", resultados: "Resultados (lucro e DRE)", gerente: "Gerente",
        simultaneidade: "Simultaneidade",
        precos: "Mudar o preço de venda"
    })
    function podeGerente(acao, consulta, semRenovar) {
        const r = Api.chamar("permissao", { acao: acao, consulta: !!consulta, semRenovar: !!semRenovar })
        return r.ok && r.dados.pode
    }
    // desistiu (opcional): chamada se a pessoa fechar o pedido da senha sem
    // liberar (Voltar ou Esc). NOTIF-03 (0.9.18).
    function comGerente(acao, depois, desistiu) {
        if (podeGerente(acao, true)) {
            depois()
            return
        }
        pedirGerente.consultar(acao, nomesDasAcoes[acao] || "", depois)
        pedirGerente.desistiu = desistiu || null
    }
    // Várias consultas de uma vez (Configurações › Simultaneidade): pede a
    // senha só se faltar alguma.
    function comGerenteVarias(acoes, oQue, depois, desistiu) {
        const faltam = acoes.filter(a => !podeGerente(a, true))
        if (faltam.length === 0) {
            depois()
            return
        }
        pedirGerente.consultarVarias(faltam, oQue, depois)
        pedirGerente.desistiu = desistiu || null
    }
    // O mesmo, para uma função demorada (roda à parte, com a tela de espera).
    // `chave`: a chave da operação da tela (FALHA-04); a mesma vai na
    // tentativa e na repetição com a senha do gerente (a senha fica presa a
    // estes dados exatos, com a chave).
    function chamarGerenteDemorado(comando, dados, texto, depois, chave) {
        if (formaErradaGerente(comando, dados, depois))
            return
        // Revisão 11, 3.4: a versão vista do trabalho entra antes da senha; o que o gerente autoriza é o que se repete.
        dados = Api.comResumo(comando, Api.comChave(dados, chave))
        Api.chamarDemorado(comando, dados, texto, r => {
            const pedeSenha = !r.ok && (r.campo === "gerente" || r.campo === "precos")
                              && !(estado.usuario && estado.usuario.gerente)
            if (!pedeSenha) {
                if (depois)
                    depois(r)
                return
            }
            pedirGerente.paraChamada(comando, dados, r.erro, () => {
                Api.chamarDemorado(comando, dados, texto, r2 => { if (depois) depois(r2) })
            }, () => {
                if (depois)
                    depois(r)
            })
        })
    }
    // H12 (dev.3.3, 2.1): a forma das chamadas com a senha do gerente é
    // (comando, dados, depois, chave). Uma função no lugar dos dados, ou um
    // "depois" que não é função, é erro do programa: antes o comando rodava e
    // a resposta se perdia em silêncio (o backup manual não mostrava nada).
    // Agora o comando não roda, e o erro vai para o registro e para a tela.
    function formaErradaGerente(comando, dados, depois) {
        if (typeof dados !== "function" && (depois === undefined || depois === null || typeof depois === "function"))
            return false
        console.error("Rustinho: chamada com a senha do gerente na forma errada: " + comando
                      + " (os dados vêm antes da função de resposta)")
        avisar("Não deu para fazer isto agora. Nada foi feito.", "erro")
        return true
    }
    function chamarGerente(comando, dados, depois, chave) {
        if (formaErradaGerente(comando, dados, depois))
            return
        dados = Api.comResumo(comando, Api.comChave(dados, chave))
        const r = Api.chamar(comando, dados)
        const pedeSenha = !r.ok && (r.campo === "gerente" || r.campo === "precos")
                          && (!(estado.usuario && estado.usuario.gerente)
                              || comando === "config_comissao_salvar" || comando === "produto_salvar"
                              || comando === "produto_variacao_criar"
                              || comando === "conflito_resolver" || comando === "pagar_alterar"
                              || comando === "produto_juntar" || comando === "produto_juncao_escolher"
                              || comando === "produto_juncao_reativar")
        if (!pedeSenha) {
            if (depois)
                depois(r)
            return
        }
        pedirGerente.paraChamada(comando, dados, r.erro, () => {
            const r2 = Api.chamar(comando, dados)
            if (depois)
                depois(r2)
        }, () => {
            if (depois)
                depois(r)
        })
    }
    PedirGerente {
        id: pedirGerente
        property bool senhaDoOlho: false
        // Enquanto o painel é modal o Qt só entrega os atalhos do próprio painel.
        Shortcut {
            sequence: "F11"
            enabled: pedirGerente.opened && pedirGerente._eDeCima
                     && pilha.currentItem?.objectName === "telaInicio"
                     && !!pilha.currentItem.universal?.pedindo
            onActivated: {
                pedirGerente.cancelarAperto()
                pedirGerente.close()
                Qt.callLater(pilha.currentItem.focarBusca)
            }
        }
        onAboutToShow: senhaDoOlho = acao === "olho"
        onClosed: senhaDoOlho = false
        onSenhaDeConsulta: geracao => {
            if (!Tema.oculto && geracao === Tema.geracaoOlho)
                janela.conferirOlho(false)
        }
    }
    ResolverAli { id: resolverAli }

    // 017 (T011): "Deixar de ser gerente" e "Sair da loja". Vazio: escolher agora quem vai cuidar da loja, para a saída que
    // já está esperando.
    function pedirSaida(tipo) {
        saidas.pedir(tipo)
    }
    SaidasDeGerente {
        id: saidas
        guardarAntes: seguir => janela.guardarAntesDeSair("Parte do preenchimento não pôde ser guardada nos Rascunhos e será perdida na sua saída.",
                                                          "Sair sem guardar", seguir)
    }

    // 010 (revisão 31, A1; M-25): o código de recuperação da loja recém-criada aparece uma vez, logo depois da
    // criação, e a janelinha só fecha pelo "Anotei" (sem a seta, sem o Esc, sem clicar fora).
    function pedirNovoCodigo() {
        if (estado.usuario?.gerente)
            codigoNovo.abrir()
    }
    JanelaCodigoNovo {
        id: codigoNovo
        onGerado: {
            if (!janela.estado.usuario?.gerente)
                return
            if (!janela.mostrarCodigoDeRecuperacao())
                janela.avisar("Não deu para mostrar o código novo. Gere outro.", "erro")
            ServicosDaTela.codigoRenovado()
        }
    }
    function mostrarCodigoDeRecuperacao() {
        if (!estado.usuario?.gerente || codigoDeRecuperacao.visible)
            return false
        const r = Api.chamar("codigo_de_recuperacao_ver")
        if (r.ok && r.dados && r.dados.codigo) {
            codigoDeRecuperacao.motivo = r.dados.texto || "O código anterior deixou de valer neste programa. Anote este:"
            codigoDeRecuperacao.codigo = r.dados.codigo
            // T022: a matriz do QR vem na mesma resposta; sem ela (o QR falhou no núcleo), só o texto aparece.
            codigoDeRecuperacao.matriz = Array.isArray(r.dados.matriz) ? r.dados.matriz : []
            // T024: o que o cartão do Print leva além do código e da matriz.
            codigoDeRecuperacao.loja = r.dados.loja || ""
            codigoDeRecuperacao.computador = r.dados.computador || ""
            codigoDeRecuperacao.geradoEm = r.dados.geradoEm || ""
            codigoDeRecuperacao.open()
            return true
        }
        return false
    }
    Painel {
        id: codigoDeRecuperacao
        soInforma: true // Ela continua aberta quando a tela troca.
        objectName: "painelCodigoDeRecuperacao"
        property string motivo: ""
        property string usuarioDoCodigo: ""
        function encerrarSessao() {
            if (!usuarioDoCodigo && !codigo && !matriz.length)
                return
            usuarioDoCodigo = ""
            motivo = ""
            codigo = ""
            matriz = []
            loja = ""
            computador = ""
            geradoEm = ""
            printDoCodigo.encerrarSessao()
            close()
        }
        onAboutToShow: usuarioDoCodigo = janela.estado.usuario?.id || ""
        Connections {
            target: Api
            function onSessaoEncerrada(motivo) { codigoDeRecuperacao.encerrarSessao() }
        }
        Connections {
            target: janela
            function onEstadoChanged() {
                const u = janela.estado.usuario
                if (codigoDeRecuperacao.usuarioDoCodigo && (!u?.gerente || u.id !== codigoDeRecuperacao.usuarioDoCodigo))
                    codigoDeRecuperacao.encerrarSessao()
            }
        }
        property string codigo: ""
        // T022 (016, D16, T5-1): a matriz do QR do mesmo código (linhas de '0' e '1'); limpa junto com o código.
        property var matriz: []
        // T024 (016): a loja, o computador e a data do cartão do Print; limpos junto com o código.
        property string loja: ""
        property string computador: ""
        property string geradoEm: ""
        // T039 parecer 2, M5: o código inteiro dentro da parte à vista da rolagem. Com letra maior (outro sistema) ou
        // janela baixa, a rolagem pode deixar o código fora da vista; aí o "Anotei" espera e a nota pede para rolar,
        // para ninguém fechar a janelinha sem ter visto o código (ele não aparece outra vez).
        readonly property bool codigoAVista: rolagemDoCodigo.height > 0
            && rolagemDoCodigo.contentY <= gradeDoCodigo.y + codigoMostrado.y + 1
            && rolagemDoCodigo.contentY + rolagemDoCodigo.height + 1
               >= gradeDoCodigo.y + codigoMostrado.y + codigoMostrado.height
        comSeta: false
        closePolicy: Popup.NoAutoClose
        // T022: na janela larga o QR fica ao lado do código; a janelinha alarga para a letra do código não encolher.
        width: Math.min(Tema.estreito ? 520 : 760, Tema.largura - 24)
        // T022 (revisão 30, achado 6): o código e a matriz são limpos aqui, em qualquer saída da janelinha (o
        // "Anotei", o "Fechar mesmo assim" e o que vier depois); nenhum caminho guarda o código depois de fechar.
        // Revisão 31, N3: menos quando a guia "Ver o registro" fecha as janelinhas para reabri-las na volta
        // (fechandoParaGuia): o núcleo já entregou o código e não o dá de novo.
        // T024 (D18, S-17): no Windows, a janela sai das capturas enquanto o código está à vista (nos outros sistemas
        // a chamada não faz nada).
        onOpened: {
            Sistema.excluir_da_captura(true)
            ajusteDoCodigo.vezes = 0
            ajusteDoCodigo.restart()
        }
        onClosed: {
            Sistema.excluir_da_captura(false)
            printDoCodigo.limpar()
            if (fechandoParaGuia)
                return
            usuarioDoCodigo = ""
            motivo = ""
            codigo = ""
            matriz = []
            loja = ""
            computador = ""
            geradoEm = ""
        }
        // T039 (rodada t039e, T-27 em 340 × 480): a nota de rolar ocupa lugar; quando ela aparecia num tamanho de
        // passagem, a rolagem encolhia e o código ficava preso fora da vista mesmo no tamanho em que caberia. Depois de
        // abrir e de cada mudança do tamanho da janela, a rolagem leva o código para a vista quando ele cabe nela.
        // Só nesses momentos: a rolagem que a pessoa faz (para reler o título, por exemplo) não é desfeita.
        function trazerCodigoAVista() {
            const f = rolagemDoCodigo
            const maximo = Math.max(0, f.contentHeight - f.height)
            if (f.contentY > maximo)
                f.contentY = maximo
            const topo = gradeDoCodigo.y + codigoMostrado.y
            const fim = topo + codigoMostrado.height
            if (codigoAVista || f.height < codigoMostrado.height)
                return
            f.contentY = fim > f.contentY + f.height ? Math.min(maximo, fim - f.height) : Math.max(0, topo)
        }
        contentItem: ColumnLayout {
            spacing: Tema.estreito ? 10 : 14
            // A rolagem espera o arranjo assentar (a nota some, a rolagem cresce) e confere de novo, até 3 vezes.
            Timer {
                id: ajusteDoCodigo
                property int vezes: 0
                interval: 80
                onTriggered: {
                    if (!codigoDeRecuperacao.opened)
                        return
                    codigoDeRecuperacao.trazerCodigoAVista()
                    if (++vezes < 3)
                        restart()
                }
            }
            Connections {
                target: Tema
                function onAlturaChanged() { ajusteDoCodigo.vezes = 0; ajusteDoCodigo.restart() }
                function onLarguraChanged() { ajusteDoCodigo.vezes = 0; ajusteDoCodigo.restart() }
            }
            // T022: na janela estreita, com o QR em cima, o miolo rola se não couber, e o "Anotei" fica sempre à vista.
            Flickable {
                ArrastoLista {}
                id: rolagemDoCodigo
                implicitHeight: mioloDoCodigo.implicitHeight
                contentHeight: mioloDoCodigo.implicitHeight
                contentWidth: width
                interactive: contentHeight > height + 0.5
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.minimumHeight: 60
                ColumnLayout {
                    id: mioloDoCodigo
                    width: rolagemDoCodigo.width
                    spacing: Tema.estreito ? 10 : 14
                    // T022: 22 px no estreito para o título caber numa linha em 340 × 480 (com 30 px ele quebra em
                    // duas, e o código e o QR não cabem juntos à vista acima do "Anotei"); 30 px no largo, como antes.
                    Titulo {
                        text: "Código de recuperação"
                        font.pixelSize: Tema.estreito ? 22 : 30
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                    Nota {
                        objectName: "porQueOCodigoAparece"
                        text: codigoDeRecuperacao.motivo
                        Layout.fillWidth: true
                    }
                    Nota {
                        text: "Ele também abre a cópia de segurança da loja. Confira letra por letra, guarde longe do computador. Não aparece outra vez."
                        Layout.fillWidth: true
                    }
                    // T022 (contrato_telas §9): o QR de 176 px ao lado do código; na janela estreita, em cima dele, com
                    // 140 px. Sem a matriz (o QR falhou no núcleo), ele não aparece e o código ocupa a linha toda.
                    GridLayout {
                        id: gradeDoCodigo
                        columns: Tema.estreito ? 1 : 2
                        columnSpacing: 20
                        // T022 (rodada t022b): no Qt 6.8.3 a linha do código sai 1 px mais alta e passava da área à
                        // vista em 340 × 480; com 6 px entre o QR e o código os dois cabem inteiros nos dois Qt.
                        rowSpacing: Tema.estreito ? 6 : 10
                        Layout.fillWidth: true
                        MatrizQr {
                            id: qrDoCodigo
                            objectName: "qrDoCodigoDeRecuperacao"
                            matriz: codigoDeRecuperacao.matriz
                            tamanho: Tema.estreito ? 140 : 176
                            visible: modulos > 0
                            Layout.preferredWidth: tamanho
                            Layout.preferredHeight: tamanho
                            Layout.alignment: Qt.AlignHCenter | Qt.AlignVCenter
                        }
                        // T024c (RCOP; D28 e D34 da 016): o código num Text de leitura, sem seleção, sem copiar, sem
                        // botão de copiar e sem reticências, fora do olho (não é valor). Em 5 grupos de 4 (o núcleo os
                        // forma), com letra grande; a letra só diminui quando a largura não cabe (fontSizeMode), e o
                        // código nunca é cortado. O despejo dos testes o mascara (segredoNoDespejo).
                        Text {
                            id: codigoMostrado
                            objectName: "codigoDeRecuperacaoMostrado"
                            property bool segredoNoDespejo: true
                            text: codigoDeRecuperacao.codigo
                            textFormat: Text.PlainText
                            color: Tema.tintaNo(palette.window)
                            font.family: Tema.texto
                            font.weight: Font.DemiBold
                            font.letterSpacing: 1
                            font.pixelSize: Tema.estreito ? 26 : 34
                            fontSizeMode: Text.HorizontalFit
                            minimumPixelSize: 16
                            wrapMode: Text.NoWrap
                            elide: Text.ElideNone
                            horizontalAlignment: Text.AlignHCenter
                            Layout.fillWidth: true
                            Layout.alignment: Qt.AlignVCenter
                        }
                    }
                    // Revisão 32, achado 3 (S-16, D18; contrato §9 "Embaixo"): a legenda do QR, embaixo do código, para
                    // ninguém fotografar a tela (a foto vai à galeria na nuvem). Sem o QR, ela não aparece.
                    Nota {
                        objectName: "legendaDoQr"
                        text: "Leia o QR com um gerenciador de senhas, ou imprima a imagem. Não fotografe a tela."
                        visible: qrDoCodigo.visible
                        Layout.fillWidth: true
                    }
                }
            }
            Nota {
                objectName: "notaRolarAteOCodigo"
                text: "Role para ver o código inteiro. O “Anotei” libera quando ele aparece."
                visible: !codigoDeRecuperacao.codigoAVista
                Layout.fillWidth: true
            }
            RowLayout {
                spacing: 10
                Layout.alignment: Qt.AlignRight
                // T024 (016, D17): o Print salva o cartão do código como imagem, pelo diálogo de salvar do sistema. Sem
                // a matriz (o QR falhou no núcleo), não há cartão, e o botão não aparece. Não fecha a janelinha.
                Botao {
                    objectName: "botaoPrintDoCodigo"
                    text: "Print"
                    tipo: "secundario"
                    visible: codigoDeRecuperacao.matriz.length > 0
                    onClicked: printDoCodigo.comecar(JSON.stringify({
                                                         codigo: codigoDeRecuperacao.codigo,
                                                         matriz: codigoDeRecuperacao.matriz,
                                                         loja: codigoDeRecuperacao.loja,
                                                         computador: codigoDeRecuperacao.computador,
                                                         geradoEm: codigoDeRecuperacao.geradoEm
                                                     }), codigoDeRecuperacao.geradoEm)
                }
                Botao {
                    text: "Anotei"
                    icone: "check"
                    enabled: codigoDeRecuperacao.codigoAVista
                    // T022 (revisão 30, achado 6): quem limpa o código e a matriz é o onClosed do Painel (o T-26 o
                    // confere).
                    onClicked: {
                        if (!codigoDeRecuperacao.opened || !codigoDeRecuperacao.codigoAVista)
                            return
                        const r = Api.chamar("codigo_de_recuperacao_anotado")
                        if (!r.ok) {
                            janela.avisar("Não foi possível confirmar. Tente de novo.", "erro")
                            return
                        }
                        codigoDeRecuperacao.close()
                    }
                }
            }
        }
    }

    PrintDoCodigo { id: printDoCodigo }

    // `opcoes` (só o abismo as usa): o botão do aviso e o assunto dele; veja FilaDoAbismo.mostrar.
    function avisar(texto, tipo, opcoes) {
        // I6: a repetição devolveu "ok" sem gravar de novo (a operação já estava feita).
        if (tipo === "ok" && Api.repetidaAgora) {
            Api.repetidaAgora = false
            texto = "Já estava feito. " + texto
        }
        if (abismoServe || filaDoAbismo.total > 0)
            filaDoAbismo.mostrar(texto, tipo, opcoes)
        else
            aviso.mostrar(texto, tipo)
    }

    // O que o aviso dizia já se resolveu por outro caminho: ele sai, sem ninguém o dispensar.
    function retirarAviso(assunto) { filaDoAbismo.retirar(assunto) }

    // O botão de um aviso vai levar a outra tela. Ela abriria atrás da janelinha aberta: antes, a janelinha guarda o que a
    // pessoa fez e fecha (Painel.darLugar). A que pergunta algo, ou não tem como guardar, fica, e ninguém sai do lugar.
    readonly property bool podeAnotarJanelinhas: janelinhasAbertas.some(p => p?.guardaDoPainel?.comando)
            && janelinhasAbertas.every(p => p && (p.soInforma || p.guardaDoPainel?.comando))
    function janelinhasDaoLugar() {
        if (podeAnotarJanelinhas) {
            if (!guardarJanelinhas())
                return false
            for (const p of janelinhasAbertas.slice().reverse())
                p.close()
            return true
        }
        const abertas = janelinhasAbertas.filter(janelinhaViva).reverse()
        if (abertas.some(p => typeof p.darLugar !== "function")) {
            avisar("Primeiro feche a janelinha que está aberta.", "info", { assunto: "janelinha_aberta", lugar: "" })
            return false
        }
        if (!abertas.every(p => p.darLugar())) {
            avisar("Não foi possível guardar o que você fez aqui. Continue por aqui ou tente de novo.", "erro")
            return false
        }
        for (const p of abertas)
            p.close()
        return true
    }

    // Celular: a câmera lê um código de barras e devolve o texto.
    function lerCodigo(depois) {
        if (leitorCodigo.item)
            leitorCodigo.item.ler(depois)
        else
            avisar("A câmera não abriu neste aparelho.", "erro")
    }
    Loader {
        id: leitorCodigo
        active: Tema.celular
        source: Tema.celular ? Qt.resolvedUrl("../qml_android/LeitorCamera.qml") : ""
    }

    // `enterConfirma` (R8): opcional; sem ele, a pergunta de perigo não confirma com o Enter.
    function confirmar(titulo, mensagem, textoBotao, funcao, tipo, enterConfirma) {
        dialogo.perguntar(titulo, mensagem, textoBotao, funcao, tipo, enterConfirma)
    }
    // 016 T038 (contrato §6): a pergunta com um segundo botão que só fecha ("Manter" no "Desfazer este lote?").
    function confirmarComManter(titulo, mensagem, textoBotao, funcao, tipo, textoManter, aoManter) {
        dialogo.prepararPergunta(titulo, mensagem, textoBotao, funcao, tipo, false)
        dialogo.textoOutro = textoManter || "Manter"
        dialogo.aoOutro = aoManter || (() => {})
        dialogo.aoDesistir = aoManter || null
        dialogo.mostrarPergunta()
    }

    // 016 T024 (D31): a pergunta com um segundo caminho principal (o Print na nuvem: "Escolher outro lugar"). O botão
    // de confirmar é o secundário e não abre com o foco: o Enter escolhe o caminho seguro.
    // `aoDesistir` (revisão 36, m4): opcional; roda quando a pessoa fecha com o Esc ou a seta.
    function confirmarComOutro(titulo, mensagem, textoBotao, funcao, textoOutro, aoOutro, aoDesistir) {
        dialogo.prepararPergunta(titulo, mensagem, textoBotao, funcao, "secundario", false)
        dialogo.textoOutro = textoOutro
        dialogo.aoOutro = aoOutro
        dialogo.aoDesistir = aoDesistir || null
        dialogo.mostrarPergunta()
    }

    // T081 F2 (dono, 09/12): a janelinha de descartar oferece também "Anotar", que guarda o preenchimento nos
    // Rascunhos (marcado como deixado para depois) e volta. `anotar` devolve true quando guardou; só então avisa e
    // volta — se não deu para guardar, a pessoa fica na tela com tudo o que tinha.
    function confirmarDescarteOuAnotar(titulo, mensagem, aoDescartar, anotar) {
        // 024 T054: a pessoa já escolheu "Anotar" numa janelinha desta tela. Guarda de novo, com o que mudou depois, e
        // sai: a mesma pergunta não aparece duas vezes. Se não der para guardar, pergunta como sempre.
        if (janela.telaJaAnotada && janela.telaJaAnotada === pilha.currentItem
                && janelinhasAbertas.length === 0 && anotar()) {
            janela.telaJaAnotada = null
            avisar("Anotado nos Rascunhos.", "ok")
            voltar()
            return
        }
        dialogo.perguntarComAnotar(titulo, mensagem, aoDescartar, () => {
            if (anotar()) {
                avisar("Anotado nos Rascunhos.", "ok")
                voltar()
            } else {
                avisar("Não foi possível anotar. O que você preencheu continua aqui.", "erro")
            }
        })
    }

    // 024 T054 (`02c` §1, item 2): a mesma pergunta quando o que está preenchido é uma janelinha. "Anotar" e "Descartar"
    // fecham só a janelinha; a pessoa continua na tela. Se não der para guardar, a janelinha fica aberta como estava.
    // `noRascunhoDaTela`: o preenchimento da janelinha mora no rascunho da própria tela (ex.: a contagem do caixa).
    // Anotado ali, a saída da tela guarda e sai sem perguntar de novo, até outra janelinha dela abrir: o que for
    // preenchido na tela depois do "Anotar" também é guardado, sem oferecer "Descartar".
    property var telaJaAnotada: null
    onJanelinhasAbertasChanged: if (janelinhasAbertas.length > 0) telaJaAnotada = null
    function confirmarDescarteOuAnotarNaJanelinha(titulo, mensagem, janelinha, aoDescartar, anotar, noRascunhoDaTela) {
        const fechar = () => {
            if (janelinhaViva(janelinha))
                janelinha.close()
        }
        dialogo.perguntarComAnotar(titulo, mensagem, () => {
            if (aoDescartar && aoDescartar() === false)
                return
            fechar()
        }, () => {
            if (anotar()) {
                avisar("Anotado nos Rascunhos.", "ok")
                fechar()
                janela.telaJaAnotada = noRascunhoDaTela === true ? pilha.currentItem : null
            } else {
                avisar("Não foi possível anotar. O que você preencheu continua aqui.", "erro")
            }
        })
    }

    // 016 T081 F5 (dono, 09/12): mescla de três vias do rascunho retomado, campo a campo do `coletar()` da tela.
    // `base` é a ficha como estava quando o rascunho começou; `anotado`, o rascunho; `atual`, o cadastro de agora.
    // Mudou só no rascunho: fica o anotado. Mudou só no cadastro: fica o de agora. Mudou nos dois, cada um de um
    // jeito: vai para `conflitos` (a pessoa escolhe). Campo que a base não tem (rascunho de antes) fica o anotado.
    function mesclarRascunho(base, anotado, atual) {
        // Revisão 33, R1: a base e o anotado voltam do núcleo com as chaves em ordem alfabética (serde_json sem
        // preserve_order) e o atual vem do coletar() na ordem em que a tela monta. A comparação é pela forma canônica
        // (chaves ordenadas em todos os níveis); sem isso, preços, aplicações e veículos iguais pareciam mudados.
        const canonico = v => {
            if (Array.isArray(v))
                return v.map(canonico)
            if (v !== null && typeof v === "object") {
                const o = {}
                for (const k of Object.keys(v).sort())
                    o[k] = canonico(v[k])
                return o
            }
            return v === undefined ? null : v
        }
        const json = v => JSON.stringify(canonico(v))
        const ficha = Object.assign({}, anotado)
        const conflitos = []
        for (const k of Object.keys(anotado)) {
            if (k === "id" || !(k in atual) || !base || !(k in base))
                continue
            const mudouAqui = json(anotado[k]) !== json(base[k])
            const mudouLa = json(atual[k]) !== json(base[k])
            if (!mudouAqui)
                ficha[k] = atual[k]
            else if (mudouLa && json(anotado[k]) !== json(atual[k]))
                conflitos.push({ chave: k, agora: atual[k], anotado: anotado[k] })
        }
        return { ficha: ficha, conflitos: conflitos }
    }

    // Mostra os conflitos da mescla (já com rótulo e textos) e devolve as escolhas ({ chave: "agora" | "anotado" }).
    function escolherDoRascunho(conflitos, aoEscolher, aoDesistir) {
        escolhaDoRascunho.mostrar(conflitos, aoEscolher, aoDesistir)
    }
    EscolhaDoRascunho { id: escolhaDoRascunho }

    // ---------------------------------------------------------------------
    // Navegação guiada (0.9.16). Quando uma operação não pode seguir porque
    // falta um cadastro ou uma configuração, o núcleo recusa com
    // campo = "requisito:<id>". guiar() leva ao lugar de resolver, pela mesma
    // pilha de telas; a tela de origem continua viva embaixo, com tudo o que
    // estava nela. A tela de destino avisa quando salvou (concluirGuia(true));
    // a volta só acontece quando o núcleo confirma que o requisito foi
    // satisfeito. Desistir (concluirGuia(false)) volta sem marcar nada.
    // Uma guia de cada vez; a operação original nunca é repetida sozinha.
    //
    // Cada requisito diz onde se resolve (a tela, a parte dela e os campos).
    readonly property var requisitos: ({
        "modo.seguro": {
            tela: "TelaConfiguracoes", propriedades: { secao: "backup" }, campos: ["restaurar"],
            mesmaTela: true, titulo: "Modo seguro", texto: "Escolha um backup para restaurar."
        },
        "loja.cnpj": {
            tela: "TelaConfiguracoes", propriedades: { secao: "loja" }, campos: ["cnpj"],
            titulo: "Falta o CNPJ da loja",
            texto: "Digite o CNPJ e toque em Salvar (F2). Depois o Rustinho volta para %1."
        },
        "loja.uf_cnpj": {
            tela: "TelaConfiguracoes", propriedades: { secao: "loja" }, campos: ["uf_cnpj"],
            mesmaTela: true,
            titulo: "Faltam o estado e o CNPJ da loja",
            texto: "Escolha o estado, digite o CNPJ e toque em Salvar (F2). Depois o Rustinho volta para %1.",
            // Quando só um dos dois falta.
            falta: {
                uf: { titulo: "Falta o estado da loja", salvo: "Estado da loja salvo.",
                      texto: "Escolha o estado e toque em Salvar (F2). Depois o Rustinho volta para %1." },
                cnpj: { titulo: "Falta o CNPJ da loja", salvo: "CNPJ da loja salvo.",
                        texto: "Digite o CNPJ e toque em Salvar (F2). Depois o Rustinho volta para %1." }
            }
        },
        // Caso 6 (0.9.18): rascunho de OS novo bloqueado por um caixa sem
        // versão confirmada. Só a pedido (botão "Ver caixas" na saída da OS);
        // o gerente decide (atualizar o caixa ou retirá-lo da loja). O
        // rascunho não é salvo sozinho na volta.
        "caixas.rascunho": {
            tela: "TelaConfiguracoes", propriedades: { secao: "caixas" }, campos: ["caixa_bloqueando"],
            titulo: "Atualize o Rustinho para guardar o rascunho da ordem de serviço",
            texto: "Atualize o Rustinho no caixa aceso. Se ele saiu de uso, peça ao gerente que o retire da loja. Depois o Rustinho volta para %1."
        },
        // Caso 7 (dev3.3): operação com dinheiro de um registro
        // comprovadamente inconsistente. O id traz o registro exato
        // ("caixas.referencia|<tabela>|<chave>"); a linha dele fica acesa.
        // Só a pedido ("Ver o registro"); a decisão é do gerente (aceitar como
        // está ou restaurar o backup do caixa de origem). Na volta, a operação
        // NÃO é refeita: a janelinha dela reabre como estava.
        "caixas.referencia": {
            tela: "TelaConfiguracoes", propriedades: { secao: "caixas" }, campos: ["referencia"],
            titulo: "Este registro não confere entre os caixas",
            texto: "O gerente decide aqui. Depois o Rustinho volta para %1."
        },
        // 016 T086 (dono, 10/12): sem o botão "Caixa" na venda, o "Receber" com o caixa fechado leva ao Caixa
        // (Abrir o caixa); aberto, o Rustinho volta à venda e o recebimento abre com o carrinho como estava.
        "caixa.aberto": {
            tela: "TelaCaixa", propriedades: {}, campos: ["troco"],
            titulo: "Abra o caixa para receber",
            texto: "Conte o troco da gaveta e toque em Abrir caixa. Depois o Rustinho volta para %1."
        },
        // 016 T038 (R1.10, T-12): os itens de XML com disputa de código entre caixas se resolvem
        // em Diferenças entre caixas; quando não sobra nenhum, o Rustinho volta ao assistente.
        "pecas.disputa": {
            tela: "TelaDuplicatas", propriedades: {}, campos: ["disputa"],
            titulo: "Itens de XML para conferir",
            texto: "Escolha a peça de cada item em Diferenças entre caixas. Depois o Rustinho volta para %1."
        }
    })
    property var guiaAtiva: null
    // O fim da guia, na tela em que ela começou: { tela, botao, texto }. Com um botão a tocar, a frase e a luz nele ficam até o
    // toque; sem botão, só a frase, que passa sozinha. Fora dessa tela, nada disso aparece (BUG-20261118-FXVT).
    property var fimDaGuia: null
    // NCG-1 / NCG-2 (0.9.19-dev.1): validação progressiva guiada no mesmo formulário.
    // { tela, obterPendencias, satisfeito, ultimoCampo }
    property var validacaoAtiva: null
    // NCG-3 (0.9.19-dev.1): pilha de suspensões da navegação livre por F11 (sem banner "Você veio de...").
    property var pilhaSuspensaoF11: []
    property bool retornandoDeF11: false

    // Motor único de movimento (P6 / MG-1..MG-8 / MG-D4).
    readonly property bool movimentoAtivo: movimento.ativo
    function rolarSuave(area, destinoY, opcoes) { movimento.rolarSuave(area, destinoY, opcoes) }
    function rolarAteItem(area, item, folga, aoTerminar, aoAtualizar) {
        movimento.rolarAteItem(area, item, folga, aoTerminar, aoAtualizar)
    }
    function rolarAteIndice(lista, indice, modo, aoTerminar) {
        movimento.rolarAteIndice(lista, indice, modo, aoTerminar)
    }

    // Chamada pela tela de origem com a resposta recusada do núcleo. Devolve
    // true se a guia começou (ou já estava em andamento): a tela não precisa
    // fazer mais nada além de guardar o próprio estado.
    // textoSatisfeito (B-2 da revisão): a mensagem da volta quando não há operação a concluir (a guia veio de
    // uma notificação do Início).
    // fim: função que diz, já com a tela de volta, qual botão falta tocar; `null`, nenhum; `false`, a volta não diz nada.
    function guiar(campo, motivo, aoVoltar, textoSatisfeito, fim) {
        if (typeof campo !== "string" || campo.indexOf("requisito:") !== 0)
            return false
        const id = campo.slice("requisito:".length)
        // Um requisito pode trazer o registro exato depois de "|" (caso 7):
        // o mapa é pela primeira parte; o núcleo confere pelo id inteiro.
        const partes = id.split("|")
        const req = requisitos[partes[0]]
        if (!req)
            return false
        if (estado.modoSeguro && id !== "modo.seguro") {
            const aviso = telaPartida?.presas()[0]
            if (aviso)
                ++aviso.vezes
            return false
        }
        if (guiaAtiva)
            return true
        encerrarValidacaoProgressiva()
        acabarFimDaGuia()
        const origem = pilha.currentItem
        const mesmaTela = req.mesmaTela === true && origem
                          && typeof origem.iniciarGuiaNaMesmaTela === "function"
        const g = {
            id: id, requisito: req, origem: origem, motivo: motivo || "", aoVoltar: aoVoltar,
            textoSatisfeito: textoSatisfeito || "", fim: fim,
            // Onde a pessoa estava escrevendo, para o cursor voltar; e se a tela já mudou.
            cursor: lerCursor(), comecou: false,
            alvo: partes.length > 2 ? { tabela: partes[1], chave: partes.slice(2).join("|") } : null,
            mesmaTela: !!mesmaTela,
            // Para a orientação ("Depois o Rustinho volta para Compras"): toda
            // tela tem nomeNaNavegacao.
            origemNome: (origem && origem.nomeNaNavegacao) ? origem.nomeNaNavegacao : "a tela de antes"
        }
        guiaAtiva = g
        if (!pedirAli(g))
            levarNaGuia(g)
        return true
    }
    // A frase primeiro. A tela só muda com o vão parado (e sem janelinha na frente).
    function levarNaGuia(g) {
        guiaOrientar("")
        quandoOVaoParar(() => comecarGuia(g))
    }
    // Dono, 29/12/2026: faltando um dado só, ele é pedido no próprio vão, e ninguém sai da tela. O que não cabe num campo, dois
    // dados ou a mesma tela continuam na guia que leva até lá.
    function pedirAli(g) {
        const aqui = folhaDoVao && !g.mesmaTela
        if (estado.modoSeguro || (!aqui && !g.requisito.falta))
            return false
        const r = Api.chamar("requisito_conferir", { id: g.id })
        if (aqui && r.ok && r.dados.satisfeito) {
            concluirGuia(true)
            return true
        }
        const faltam = r.ok && r.dados.faltam || []
        if (faltam.length !== 1 || !resolverAli.sabe(faltam[0]))
            return false
        g.soFalta = g.requisito.falta ? g.requisito.falta[faltam[0]] : null
        if (g.soFalta && g.textoSatisfeito !== "")
            g.textoSatisfeito = g.soFalta.salvo
        if (!aqui)
            return false
        g.falta = faltam[0]
        g.pedeGerente = r.dados.pedeGerente
        abrirPedidoDaGuia(g, "")
        return true
    }
    // Depois de quem chamou acabar: a janelinha dele (Trazer cadastros) ainda vai fechar, e o pedido toma o lugar dela no mesmo
    // vão. Sem ela, a tela se arruma primeiro (a linha dos arquivos que esperam acabou de entrar): o vão não parte um campo.
    Timer {
        id: telaArrumada
        interval: 35
        property var abrir: null
        onTriggered: abrir()
    }
    function abrirPedidoDaGuia(g, escrito) {
        const abrir = () => {
            if (guiaAtiva !== g)
                return
            if (pilha.currentItem !== g.origem) {
                abandonarGuia(g)
                return
            }
            // A resposta só chega com o pedido fechado: o que a origem abrir em seguida (o recebimento) não disputa com ele.
            resolverAli.pedir(g.id, g.falta, g.pedeGerente, g.motivo, escrito, (como, digitado) => {
                if (guiaAtiva !== g)
                    return
                // O pedido já saiu e a próxima janela ainda não abriu. Um segundo clique
                // em "Abrir caixa" cairia no botão que apareceu embaixo, no Vender.
                if (como === "resolvido")
                    cliqueDescartado.restart()
                if (como === "desistiu") {
                    concluirGuia(false)
                } else if (como === "tela" || !concluirGuia(true)) {
                    g.levar = digitado
                    levarNaGuia(g)
                }
            })
        }
        telaArrumada.abrir = abrir
        Qt.callLater(() => {
            if (partida.item && partida.item.comFolha)
                abrir()
            else
                telaArrumada.restart()
        })
    }
    function comecarGuia(g) {
        if (guiaAtiva !== g)
            return
        if (pilha.currentItem !== g.origem) {
            abandonarGuia(g)
            return
        }
        g.comecou = true
        if (g.mesmaTela) {
            g.origem.iniciarGuiaNaMesmaTela(g)
            return
        }
        abrir(g.requisito.tela, Object.assign({}, g.requisito.propriedades, { guia: g }), () => {
            // A senha foi cancelada antes de haver uma tela de destino para cuidar da volta.
            if (guiaAtiva !== g || pilha.currentItem !== g.origem)
                return
            if (g.levar === undefined) {
                concluirGuia(false)
                return
            }
            // Ela veio do pedido no vão: volta a ele, com o que já estava escrito.
            g.comecou = false
            guia.encerrar()
            abrirPedidoDaGuia(g, g.levar)
        })
    }
    // A tela de destino mostra qual campo destacar (e a rolagem dele).
    // MG-15: `aoChegar` é chamado somente depois que a rolagem concluir e o destaque aparecer.
    // Retorna true quando a janela assumiu o callback `aoChegar`.
    // T077: `acesos` (opcional) são todos os campos que faltam, acesos juntos; `item` guia a rolagem.
    function guiaDestacar(item, rolagem, aoChegar, acesos) {
        if (!guiaAtiva)
            return false
        guia.destacar(item, rolagem, false, aoChegar, acesos)
        return true
    }
    // T077: a tela muda os campos acesos (um foi preenchido e apaga; os outros continuam).
    function guiaAcender(acesos) {
        if (guiaAtiva)
            guia.definirPecas(acesos)
    }
    // MG-5: preserva o destaque preso ao registro durante recarga de lista.
    function guiaIniciarRecargaLista() {
        if (guiaAtiva || validacaoAtiva || guia.destacando)
            guia.iniciarRecargaLista()
    }
    function guiaAtualizarRegistro(novoItem) {
        if (guiaAtiva || validacaoAtiva || guia.recarregandoLista)
            guia.atualizarItemDoRegistro(novoItem)
    }
    // 9a, 9c e 10a (C8, dev3.3): a notificação levou ao registro exato (um
    // só). Só o destaque visual, sem guia e sem orientação; some sozinho em
    // alguns segundos ou quando a tela sai. Nada é escolhido nem resolvido por
    // aqui: a decisão continua com a pessoa (e, no que é dele, com o gerente).
    function destacarAlvo(item, rolagem, aoChegar) {
        if (guiaAtiva || validacaoAtiva || !item)
            return
        acabarFimDaGuia()
        fimDoDestaque.restart()
        guia.destacar(item, rolagem, true, () => {
            if (!guiaAtiva && !validacaoAtiva)
                fimDoDestaque.restart()
            if (typeof aoChegar === "function")
                aoChegar()
        })   // o véu leve (I4)
    }
    Timer {
        id: fimDoDestaque
        interval: 6000
        onTriggered: if (!janela.guiaAtiva && !janela.validacaoAtiva && !janela.fimDaGuia) guia.semDestaque()
    }
    // O destino muda a orientação (vazio = a de sempre do requisito). `titulo`, quando ele diz em que passo a pessoa está.
    function guiaOrientar(texto, titulo) {
        if (!guiaAtiva)
            return
        const frase = guiaAtiva.soFalta || guiaAtiva.requisito, deSempre = frase.texto
        // NCG-2: enquanto a pendência existir, a orientação permanece visível (persistente).
        guia.mostrar("pendente", titulo || frase.titulo,
                     texto || (deSempre.includes("%1") ? deSempre.arg(guiaAtiva.origemNome) : deSempre), false, true)
    }
    // O destino tentou salvar e não deu: continua lá, com o que foi digitado.
    function guiaFalhou(mensagem) {
        if (guiaAtiva)
            guia.mostrar("erro", "Não foi salvo", mensagem, false, true)
    }
    function finalizarRetornoGuia(g, satisfeito) {
        // BUG-20261118-SJ7F (lacuna 14, caso 7i) e BUG-20261118-FXVT:
        // a frase pertence estritamente à tela de origem; se a sessão caiu ou a
        // tela de origem já saiu (ou deixou de ser a atual), nada vai para outra tela.
        if (janela.voltandoParaEntrada || pilha.currentItem !== g.origem) {
            calarGuia()
            return
        }
        // Só depois de `aoVoltar`, que pode mudar os botões à vista. A frase de antes fica até lá, e o vão não fecha no meio.
        if (satisfeito)
            Qt.callLater(() => dizerOFimDaGuia(g))
        devolverCursor(g.cursor)
        // No Fiscal embutido, o retorno na mesma tela atualiza os dados sem
        // recarregar a lista de regras de ST que pode ter edições pendentes.
        if (!g.mesmaTela && g.aoVoltar)
            g.aoVoltar(satisfeito)
    }
    // A frase da guia que acabou ainda está à vista, e nada novo tomou o lugar dela.
    function calarGuia() {
        if (!guiaAtiva && !validacaoAtiva && !fimDaGuia)
            guia.encerrar()
    }
    function dizerOFimDaGuia(g) {
        if (guiaAtiva || validacaoAtiva || fimDaGuia)
            return
        const botao = pilha.currentItem !== g.origem ? false : typeof g.fim === "function" ? g.fim() : null
        if (botao === false)
            guia.encerrar()
        else
            mostrarFimDaGuia({ tela: g.origem, botao: botaoAVista(botao) ? botao : null,
                               texto: g.textoSatisfeito || "Pronto. Pode continuar." })
    }
    function mostrarFimDaGuia(f) {
        fimDaGuia = f
        if (f.botao)
            apontarBotao(f.botao)
        else
            guia.mostrar("satisfeito", f.texto, "", false, false)
    }
    // O que faltava foi feito: a frase e a luz levam ao botão que a pessoa ia tocar. Quem toca é ela.
    function apontarBotao(botao) {
        guia.mostrar("satisfeito", "Pronto", "Agora toque em " + botao.text + (botao.atalho ? " (" + botao.atalho + ")" : ""), false, true)
        let rolagem = botao.parent
        while (rolagem && rolagem.flickableDirection === undefined)
            rolagem = rolagem.parent
        guia.destacar(botao, rolagem, true)
    }
    function botaoAVista(botao) { return !!botao && botao.visible && botao.enabled && botao.width > 0 }
    function acabarFimDaGuia(imediato) {
        if (!fimDaGuia)
            return
        fimDaGuia = null
        guia.encerrar(imediato)
    }
    Connections {
        target: janela.fimDaGuia ? janela.fimDaGuia.botao : null
        function onClicked() { janela.acabarFimDaGuia() }
        function onVisibleChanged() { if (!janela.botaoAVista(janela.fimDaGuia?.botao)) janela.acabarFimDaGuia() }
    }
    // O destino salvou (satisfeito = true) ou a pessoa desistiu (false).
    function concluirGuia(satisfeito) {
        const g = guiaAtiva
        if (!g)
            return false
        let requisitoConfirmado = null
        if (satisfeito) {
            const r = Api.chamar("requisito_conferir", { id: g.id })
            if (!r.ok || !r.dados.satisfeito) {
                guia.mostrar("erro", g.requisito.titulo, r.ok ? r.dados.falta : r.erro, false, true)
                return false
            }
            requisitoConfirmado = r.dados
        }
        guiaAtiva = null
        const naPilha = g.origem && pilha.find(item => item === g.origem) !== null
        // Desistiu: a frase e a luz somem juntas, e não vem frase depois. Resolveu: a frase espera a de fim.
        if (satisfeito && naPilha)
            guia.semDestaque()
        else
            guia.encerrar()
        if (!naPilha)
            return true
        if (g.mesmaTela) {
            depoisDaTroca(() => {
                // O3 (BUG-20261118-FXVT): reconfere a presença da origem na pilha antes de restaurar.
                if (janela.voltandoParaEntrada || !(g.origem && pilha.find(item => item === g.origem) !== null)) {
                    calarGuia()
                    return
                }
                g.origem.restaurarGuiaNaMesmaTela(requisitoConfirmado)
                finalizarRetornoGuia(g, satisfeito)
            })
            return true
        }
        if (pilha.currentItem !== g.origem)
            pilha.pop(g.origem)
        // Só depois que a tela de origem voltou de vez (ela se atualiza ao
        // ficar ativa; a retomada vem em seguida, sem disputar com isso).
        depoisDaTroca(() => finalizarRetornoGuia(g, satisfeito))
        return true
    }

    // ---- NCG-1 e NCG-2 (0.9.19-dev.1): validação progressiva guiada no mesmo formulário ----
    // Conduz o usuário campo a campo pelas pendências detectadas ao tentar salvar;
    // a frase não some por tempo, avança sozinha quando o campo é corrigido e, no
    // fim, leva a luz ao "Salvar" da ficha (`botaoDeSalvar`), sem nunca gravar
    // automaticamente.
    function iniciarValidacaoProgressiva(telaOrigem, obterPendencias) {
        debounceValidacao.stop()
        if (guiaAtiva || !telaOrigem || typeof obterPendencias !== "function")
            return false
        const pendencias = obterPendencias()
        if (!Array.isArray(pendencias) || pendencias.length === 0) {
            encerrarValidacaoProgressiva(telaOrigem)
            return false
        }
        acabarFimDaGuia()
        validacaoAtiva = {
            tela: telaOrigem,
            obterPendencias: obterPendencias,
            total: pendencias.length,
            satisfeito: false,
            ultimoCampo: ""
        }
        _aplicarEtapaValidacao(pendencias)
        return true
    }

    function _aplicarEtapaValidacao(pendencias) {
        if (!validacaoAtiva || !Array.isArray(pendencias) || pendencias.length === 0)
            return
        const p = pendencias[0]
        if (typeof p.preparar === "function")
            p.preparar()
        if (p.item && p.item.erro !== undefined)
            p.item.erro = p.texto || ""
        // O total é o do começo: "Passo 2 de 3", e não uma conta que muda a cada campo.
        const total = validacaoAtiva.total = Math.max(validacaoAtiva.total, pendencias.length)
        const passo = total > 1 ? "Passo " + (total - pendencias.length + 1) + " de " + total : ""
        guia.mostrar("pendente", [passo, p.titulo].filter(t => !!t).join(". "),
                     p.texto || (p.titulo ? "" : "Confira o campo aceso."), false, true)
        // T077: todos os campos pendentes à vista ficam acesos juntos (os de outra parte da tela não aparecem e
        // ficam de fora sozinhos); o cursor vai para o primeiro.
        const acesos = pendencias.map(x => x.item).filter(x => !!x)
        if (validacaoAtiva.ultimoCampo === p.chave)
            guia.definirPecas(acesos)
        if (validacaoAtiva.ultimoCampo !== p.chave) {
            validacaoAtiva.ultimoCampo = p.chave
            const alvoItem = p.item
            const areaItem = p.rolagem || null
            const focarFn = () => {
                if (!validacaoAtiva || validacaoAtiva.ultimoCampo !== p.chave)
                    return
                if (typeof p.focar === "function")
                    p.focar()
                else if (alvoItem && typeof alvoItem.focarSempre === "function")
                    alvoItem.focarSempre()
                else if (alvoItem && typeof alvoItem.focar === "function")
                    alvoItem.focar()
                else if (alvoItem && alvoItem.combo)
                    alvoItem.combo.forceActiveFocus()
            }
            Qt.callLater(() => {
                if (!validacaoAtiva || validacaoAtiva.ultimoCampo !== p.chave)
                    return
                guia.destacar(alvoItem, areaItem, false, focarFn, acesos)
            })
        }
    }

    // Debounce gentil: impede que a validação progressiva roube o foco na 1ª letra digitada
    // de um campo livre (ex.: nome ou preço); avança automaticamente assim que a pessoa termina
    // de digitar (~600 ms) ou imediatamente ao sair do campo / tentar salvar.
    Timer {
        id: debounceValidacao
        interval: 600
        onTriggered: janela._executarReavaliacaoValidacao()
    }

    function _executarReavaliacaoValidacao() {
        if (!validacaoAtiva)
            return
        const pendencias = validacaoAtiva.obterPendencias()
        if (Array.isArray(pendencias) && pendencias.length > 0) {
            validacaoAtiva.satisfeito = false
            _aplicarEtapaValidacao(pendencias)
            return
        }
        // Tudo certo: a luz vai ao Salvar, e quem salva é a pessoa (NCG-1 / NCG-2).
        if (validacaoAtiva.satisfeito)
            return
        validacaoAtiva.satisfeito = true
        validacaoAtiva.ultimoCampo = ""
        const salvar = validacaoAtiva.tela.botaoDeSalvar
        if (botaoAVista(salvar)) {
            apontarBotao(salvar)
        } else {
            guia.semDestaque()
            guia.mostrar("satisfeito", "Pronto. Pode continuar.", "", false, true)
        }
    }

    function reavaliarValidacaoProgressiva(telaOrigem, imediato) {
        if (!validacaoAtiva || validacaoAtiva.tela !== telaOrigem)
            return
        const pendencias = validacaoAtiva.obterPendencias()
        const continuaNoMesmo = Array.isArray(pendencias) && pendencias.length > 0
                                && pendencias[0].chave === validacaoAtiva.ultimoCampo
        if (continuaNoMesmo) {
            debounceValidacao.stop()
            _aplicarEtapaValidacao(pendencias)
            return
        }
        if (imediato === true) {
            debounceValidacao.stop()
            _executarReavaliacaoValidacao()
        } else {
            debounceValidacao.restart()
        }
    }

    function encerrarValidacaoProgressiva(telaOrigem) {
        debounceValidacao.stop()
        if (!validacaoAtiva)
            return
        if (telaOrigem && validacaoAtiva.tela !== telaOrigem)
            return
        validacaoAtiva = null
        if (!guiaAtiva)
            guia.encerrar()
    }

    // Onde o cursor está, com o que está selecionado, para devolvê-lo na volta. Fora das telas (numa janelinha), vale o último
    // lugar em que ele esteve numa delas.
    function lerCursor() {
        const item = _pertenceATela(activeFocusItem, pilha) ? activeFocusItem : focoDaTela
        const escrito = item && item.cursorPosition !== undefined
        return { item: item, lugar: escrito ? item.cursorPosition : -1, de: escrito ? item.selectionStart : -1, ate: escrito ? item.selectionEnd : -1 }
    }
    function devolverCursor(c) {
        try {
            if (!c.item || !c.item.visible || !_pertenceATela(c.item, pilha.currentItem))
                return
            c.item.forceActiveFocus()
            const fim = typeof c.item.text === "string" ? c.item.text.length : c.lugar
            if (c.de !== c.ate && typeof c.item.select === "function")
                c.item.select(Math.min(c.de, fim), Math.min(c.ate, fim))
            else if (c.lugar >= 0)
                c.item.cursorPosition = Math.min(c.lugar, fim)
        } catch (e) {
            // O controle de antes pode ter sido recriado; a tela segue funcional.
        }
    }

    // ---- NCG-3 (0.9.19-dev.1): navegação livre com F11 e retorno exato sem banner ----
    // T081. O F11 chama guardarAntesDeSair para proteger o preenchimento da pilha antes de abrir a busca.
    function buscarDoPainel() {
        if (estado.usuario && !espera.visible && podeAnotarJanelinhas)
            abrirBuscaLivreF11()
    }
    function abrirBuscaLivreF11(aceitouPerda) {
        const tela = pilha.currentItem
        if (!tela)
            return
        if (aceitouPerda !== true
                && !guardarAntesDeSair("Parte do preenchimento não pôde ser guardada nos Rascunhos. Ela continua nesta tela "
                                       + "enquanto você busca, e só se perde se o computador desligar antes.",
                                       "Abrir sem guardar", () => janela.abrirBuscaLivreF11(true)))
            return
        if (podeAnotarJanelinhas && !janelinhasDaoLugar())
            return
        const snap = {
            tela: tela,
            cursor: lerCursor(),
            guiaAtiva: guiaAtiva,
            validacaoAtiva: validacaoAtiva,
            fimDaGuia: fimDaGuia,
            avisoGuia: guia.temAviso ? {
                estado: guia.estado,
                titulo: guia.titulo,
                texto: guia.texto,
                persistente: guia.persistente
            } : null,
            alvoDestaque: guia.alvo,
            aguardandoChegada: guia.aguardandoChegada || guia.chegadaDiretaPendente,
            pecasDestaque: guia.pecas,
            rolagemDestaque: guia.areaRolagem,
            veuLeve: guia.veuLeve
        }
        pilhaSuspensaoF11 = pilhaSuspensaoF11.concat([snap])
        movimento.cancelar(true)
        // Suspende visualmente a guia/validação sem cancelá-la nem mostrar banner de origem.
        guiaAtiva = null
        validacaoAtiva = null
        fimDaGuia = null
        guia.encerrar(true)
        abrir("TelaPecas")
    }

    function restaurarBuscaLivreF11() {
        if (pilhaSuspensaoF11.length === 0)
            return
        const topo = pilhaSuspensaoF11[pilhaSuspensaoF11.length - 1]
        if (!topo || pilha.currentItem !== topo.tela)
            return
        pilhaSuspensaoF11 = pilhaSuspensaoF11.slice(0, pilhaSuspensaoF11.length - 1)
        retornandoDeF11 = true
        depoisDaTroca(() => {
            Qt.callLater(() => { janela.retornandoDeF11 = false })
            if (pilha.currentItem !== topo.tela)
                return
            guiaAtiva = topo.guiaAtiva
            validacaoAtiva = topo.validacaoAtiva
            if (topo.fimDaGuia) {
                if (!topo.fimDaGuia.botao || botaoAVista(topo.fimDaGuia.botao))
                    mostrarFimDaGuia(topo.fimDaGuia)
                devolverCursor(topo.cursor)
                return
            }
            if (topo.avisoGuia)
                guia.mostrar(topo.avisoGuia.estado, topo.avisoGuia.titulo, topo.avisoGuia.texto,
                             !topo.avisoGuia.persistente, topo.avisoGuia.persistente)
            const g = topo.guiaAtiva
            // A busca veio antes de o vão parar: a guia começa agora.
            if (g && !g.comecou) {
                if (g.falta && g.levar === undefined)
                    abrirPedidoDaGuia(g, "")
                else
                    quandoOVaoParar(() => comecarGuia(g))
                return
            }
            // Uma chegada pode ter sido interrompida ou a lista pode ter recriado a linha.
            const retomada = topo.guiaAtiva && typeof topo.tela.retomarDestaqueDaGuia === "function"
                ? topo.tela.retomarDestaqueDaGuia(topo.guiaAtiva, topo.alvoDestaque, topo.aguardandoChegada) : ""
            if (retomada === "foco")
                return
            // Com a luz, o cursor é o último a chegar, como na ida.
            if (!retomada && topo.alvoDestaque && topo.alvoDestaque.visible)
                guia.destacar(topo.alvoDestaque, topo.rolagemDestaque, topo.veuLeve, () => devolverCursor(topo.cursor), topo.pecasDestaque)
            else
                devolverCursor(topo.cursor)
        })
    }
    // Roda f quando a pilha terminar a troca de telas em andamento.
    function depoisDaTroca(f) {
        if (!pilha.busy) {
            Qt.callLater(f)
            return
        }
        const quandoParar = () => {
            if (pilha.busy)
                return
            pilha.busyChanged.disconnect(quandoParar)
            Qt.callLater(f)
        }
        pilha.busyChanged.connect(quandoParar)
    }
    // As telas da guia vão sair da pilha (Início, tela de entrada, sessão
    // encerrada, backup restaurado): a guia acaba agora, antes da troca. Sem
    // isso, a faixa, o véu e o destaque apareciam por cima da tela seguinte
    // até a tela de destino ser destruída (0.9.18). O mesmo abandono que o
    // destino faz ao sair (que então não encontra mais nada a fazer).
    function largarGuia() {
        if (guiaAtiva)
            abandonarGuia(guiaAtiva)
    }
    // 010 (T019): as janelinhas com a senha do gerente ainda em conferência
    // (pedidoAperto) desistem do pedido e fecham: o resultado não chega a uma
    // tela que saiu, e a senha errada conta do mesmo jeito (parecer 71, B-1).
    function encerrarApertosDaTela() {
        for (const p of janelinhasAbertas.slice()) {
            if (!janelinhaViva(p) || p.pedidoAperto === 0)
                continue
            if (p === pedirGerente) {
                p.desistiu = null
                p.depois = null
            } else if (p === resolverAli) {
                largarGuia()
            }
            p.cancelarAperto()
            p.close()
        }
    }
    // A pilha inteira vai ser trocada (sessão encerrada, trocar de usuário,
    // backup restaurado): a pergunta e o pedido da senha do gerente que
    // estiverem abertos eram da tela (e da sessão) que sai. Fecham sem fazer
    // nada — sem confirmar e sem o "desistiu" de uma tela que já não existe.
    // Antes, ficavam abertos por cima da tela de entrada (0.9.18, frente estab).
    // Nenhuma pergunta some calada, seja da janela ou da tela que sai: a de fechar o Rustinho volta a ser um pedido de
    // fechar, conferido de novo já na tela nova; das outras, a pessoa fica sabendo o que foi feito (nada, ou só o que ela
    // já tinha confirmado nelas).
    function fecharJanelinhas() {
        const semResposta = perguntasSemResposta()
        const eraAPerguntaDeFechar = semResposta.includes(dialogo) && ePerguntaDeFechar(dialogo)
        const queriaFechar = eraAPerguntaDeFechar || fecharDepoisDaPergunta
        perguntaDeFechar = null
        fecharDepoisDaPergunta = false
        // A pilha antiga ainda está ativa durante o fechamento forçado.
        perguntaDescartarDesativado.aoTerminar = null
        perguntaDescartarDesativado.aoFechar = null
        encerrarApertosDaTela()
        dialogo.aoConfirmar = null
        dialogo.aoOutro = null
        dialogo.close()
        pedirGerente.desistiu = null
        pedirGerente.depois = null
        pedirGerente.close()
        resolverAli.aoAcabar = null
        resolverAli.close()
        perguntaDescartarDesativado.close()
        escolhaDoRascunho.aoDesistir = null
        escolhaDoRascunho.close()
        codigoNovo.close()
        saidas.fechar()
        // Num recado só, com uma pergunta por cima da outra: a fila do aviso guarda só 3.
        const perguntas = semResposta.filter(p => p !== dialogo || !eraAPerguntaDeFechar)
        const titulos = perguntas.map(p => "“" + (p.tituloDeSaida || p.titulo) + "”").join(" e em ")
        if (titulos !== "") {
            // Com uma operação ainda rodando à parte, pode ser a da janelinha: não se promete o que não se sabe. Com algo
            // gravado numa delas, o recado diz o que vale para todas.
            // Só ele pede uma conferência, e por isso fica até o clique; os outros dois só contam o que houve.
            recadoDasPerguntasPede = Sistema.ocupado()
            recadoDasPerguntas = recadoDasPerguntasPede
                ? "A tela mudou com o Rustinho ainda trabalhando em " + titulos + ". Confira se foi feito antes de repetir."
                : perguntas.some(p => p.feitoNela)
                  ? "A tela mudou antes de você terminar em " + titulos + ". Nada foi feito além do que você já tinha confirmado."
                  : "A tela mudou antes da sua resposta em " + titulos + ". Nada foi feito."
            Qt.callLater(dizerRecadoDasPerguntas)
        }
        // Duas vezes depois: o código de recuperação, que só aparece uma vez, abre antes (entrou) e a conferência o vê.
        if (queriaFechar)
            Qt.callLater(() => Qt.callLater(() => janela.fecharDepoisDoAviso()))
        // N-1 da re-revisão: as janelinhas das telas que saem não voltam (a pilha inteira vai ser trocada).
        for (const p of janelinhasAbertas.slice()) {
            if (p && p.visible && p.guardaDoPainel)
                p.close()
        }
        // A que pertence à janela e continua aberta (o código de recuperação) ainda precisa do lugar dela no vão.
        janelinhasAbertas = janelinhasAbertas.filter(janelinhaViva)
        janelinhasFechando = []
    }
    // As janelinhas abertas que perguntam algo (Painel sem `soInforma`), na ordem em que abriram. Aberta, ainda não teve
    // resposta: a resposta a fecha.
    function perguntasSemResposta() {
        return janelinhasAbertas.filter(p => janelinhaViva(p) && p.soInforma === false)
    }
    // A pergunta aberta é a de fechar o Rustinho (a da operação em andamento, ou a do código de recuperação).
    function ePerguntaDeFechar(p) {
        return p === dialogo && perguntaDeFechar !== null && dialogo.aoConfirmar === perguntaDeFechar
    }
    property string recadoDasPerguntas: ""
    property bool recadoDasPerguntasPede: false
    function dizerRecadoDasPerguntas() {
        if (recadoDasPerguntas !== "")
            avisar(recadoDasPerguntas, recadoDasPerguntasPede ? "acao" : "info")
        recadoDasPerguntas = ""
    }
    // A tela de destino saiu por outro caminho (Início, trocar de usuário):
    // a guia acaba sem voltar e sem marcar nada.
    function abandonarGuia(g) {
        if (!guiaAtiva || guiaAtiva !== g)
            return
        guiaAtiva = null
        resolverAli.aoAcabar = null
        guia.encerrar()
    }

    // Caso 7 da navegação contextual (dev3.3): a operação com dinheiro foi
    // recusada porque o registro ficou inconsistente. Decisão do gerente:
    // aqui só se oferece o caminho ("Ver o registro"); nada muda de tela sem a
    // pessoa escolher. A janelinha da operação fecha guardando o que foi
    // digitado e, na volta (resolvido ou não), reabre igual: a operação nunca
    // é repetida sozinha. Devolve true quando a recusa era essa.
    function ehReferenciaInconsistente(r) {
        return !!r && !r.ok && typeof r.campo === "string" && r.campo.indexOf("requisito:caixas.referencia|") === 0
    }
    function oferecerReferencia(r, janelinha, aoVoltar, comMotivo) {
        if (!ehReferenciaInconsistente(r))
            return false
        // B-5 da revisão: com uma guia já em andamento, não há segunda oferta; quem chamou mostra o erro.
        if (guiaAtiva)
            return false
        // B-3 da revisão: curto (o motivo completo já está na janelinha, em vermelho). N-6 da re-revisão: sem
        // janelinha (o campo da compra, lançar a compra, desfazer cheque, desfazer fechamento de comissão), a
        // primeira frase do motivo vem na oferta (qual registro e o que falta). S-1 da 2ª re-revisão: a janelinha
        // que não mostra o erro (a conferência da compra) pede o motivo na oferta com `comMotivo`.
        let motivo = ""
        if ((!janelinha || comMotivo) && typeof r.erro === "string" && r.erro !== "") {
            const fim = r.erro.indexOf(". ")
            motivo = (fim >= 0 ? r.erro.slice(0, fim + 1) : r.erro) + " "
        }
        dialogo.perguntar("Registro inconsistente",
                          motivo + "A operação não foi feita. O gerente decide em Simultaneidade › Caixas, com o registro aceso; depois você volta e conclui.",
                          "Ver o registro", () => {
            // A-1 da revisão: fecha a cadeia inteira de janelinhas abertas (a ficha e a pergunta), guardando o que
            // foi digitado, e reabre na mesma ordem na volta. O fechamento por causa da guia não dispara a ação de
            // fechar de nenhuma delas (fechandoParaGuia).
            // N-1 da re-revisão: só as janelinhas que ainda existem e estão abertas (o registro pode ter guardado
            // uma destruída), e o `fechandoParaGuia` volta a false aconteça o que acontecer.
            const cadeia = janelinhasAbertas.filter(janelinhaViva)
            if (janelinhaViva(janelinha) && cadeia.indexOf(janelinha) < 0)
                cadeia.push(janelinha)
            fechandoParaGuia = true
            try {
                for (let i = cadeia.length - 1; i >= 0; i--) {
                    try {
                        // A janelinha com preenchimento guardado (TelaReceber) fica sabendo que só pausou.
                        if (cadeia[i].pausadaPelaGuia === false)
                            cadeia[i].pausadaPelaGuia = true
                        cadeia[i].close()
                    } catch (e) {
                        // Destruída entre a conferência e o fechamento: nada a fechar.
                    }
                }
            } finally {
                fechandoParaGuia = false
            }
            guiar(r.campo, r.erro, satisfeito => {
                for (const p of cadeia) {
                    try {
                        if (p && typeof p.open === "function")
                            p.open()
                    } catch (e) {
                        // A janelinha já não existe (a tela dela saiu): nada a reabrir.
                    }
                }
                if (aoVoltar)
                    aoVoltar(satisfeito)
            })
        }, "principal")
        return true
    }
    // As janelinhas (Painel) abertas, na ordem em que abriram (A-1 da revisão).
    property var janelinhasAbertas: []
    // 016 (revisão Sonnet B4): quantas vezes um campo da tela teve o foco adiado por uma janelinha aberta (Campo).
    property int focosAdiados: 0
    // E o nome do último campo adiado (revisão Sonnet da T088, item c): o teste do Esc só conta a volta se foi a busca.
    property string ultimoFocoAdiado: ""

    function anotarFocoAdiado(nome) {
        focosAdiados++
        ultimoFocoAdiado = nome
    }

    property bool fechandoParaGuia: false
    function registrarJanelinha(p, aberta) {
        // N-1 da re-revisão: a janelinha destruída não vale `null` no JavaScript do Qt; `janelinhaViva` a reconhece.
        const lista = janelinhasAbertas.filter(x => x !== p && janelinhaViva(x))
        if (aberta)
            lista.push(p)
        janelinhasAbertas = lista
    }
    // A janelinha existe (não foi destruída) e está aberta.
    function janelinhaViva(p) {
        try {
            return !!p && typeof p.close === "function" && typeof p.open === "function" && p.opened === true
        } catch (e) {
            return false
        }
    }
    // Revisão 28 (achado 1): as janelinhas que já saíram do registro (no `aboutToHide`, guarda A4) e ainda fazem a
    // saída animada. O foco adiado do Campo espera esta lista esvaziar: no Qt 6.12, o foco dado durante a saída se
    // perde quando ela termina.
    property var janelinhasFechando: []
    function marcarFechando(p, fechando) {
        const lista = janelinhasFechando.filter(x => x !== p && janelinhaFechando(x))
        if (fechando)
            lista.push(p)
        janelinhasFechando = lista
    }
    // A janelinha existe e ainda está na saída (visível, mas já não aberta).
    function janelinhaFechando(p) {
        try {
            return !!p && typeof p.close === "function" && p.visible === true && p.opened !== true
        } catch (e) {
            return false
        }
    }

    // A restauração encerra a sessão, mas a gravação só volta depois de reabrir e conferir o banco.
    property bool backupRestaurado: false
    function pedirReabertura() { backupRestaurado = true }
    function guiarModoSeguro() {
        if (backupRestaurado) {
            close()
            return
        }
        if (!estado.usuario || !estado.modoSeguro || guiaAtiva)
            return
        const origem = pilha.currentItem, pessoa = estado.usuario.id
        // Uma senha para as três consultas. A confirmação e a gravação continuam por conta do Backup.
        comGerenteVarias(["configuracoes", "backup", "simultaneidade"], "Simultaneidade", () => {
            if (pilha.currentItem === origem && estado.usuario?.id === pessoa && estado.modoSeguro && !backupRestaurado)
                guiar("requisito:modo.seguro")
        })
    }

    // A3 (0.9.15): banco com defeito de integridade — modo seguro. Enquanto durar, o núcleo recusa toda gravação, e isso é
    // dito em todas as telas. 023 (dono, 29/12/2026): no abismo, embaixo dos avisos, numa pílula presa que só sai com o defeito.
    // Sozinha, o vão fica encostado no pé da janela (`noPe`), sem tela embaixo.
    readonly property bool modoSeguroNoAbismo: !!estado.modoSeguro && abismoServe
    readonly property bool guiaDoSeguro: guiaAtiva?.id === "modo.seguro"
    readonly property string fraseDoModoSeguro: backupRestaurado
        ? "O backup foi restaurado. Feche e abra o Rustinho para voltar a usar este caixa."
        : guiaDoSeguro && guia.frase ? guia.frase
        : "O banco de dados deste caixa tem um problema. O Rustinho bloqueou a gravação. "
          + (estado.usuario?.gerente ? "Restaure um backup bom ou chame o suporte." : "Chame o gerente para restaurar um backup bom.")
    readonly property string botaoDoSeguro: backupRestaurado ? "Fechar o Rustinho"
                                            : estado.usuario && !guiaDoSeguro ? "Restaurar um backup" : ""

    // A reserva, para quando o abismo não tem como abrir (veja `abismoServe`).
    // 016 T052 (R4.6, R4.7; D44, Decisão 4b): no cartão rosa das notificações, com o título "Atenção". Não minimiza,
    // não some com o toque e não se arrasta. O botão entra no Tab; com o foco nele, o Esc continua voltando.
    Item {
        id: faixaModoSeguro
        visible: !!janela.estado.modoSeguro && !janela.abismoServe
        anchors { left: parent.left; right: parent.right; top: parent.top }
        height: visible ? cartaoModoSeguro.implicitHeight + 16 : 0
        z: 1500
        Keys.onEscapePressed: (evento) => {
            janela.retornar(false)
            evento.accepted = true
        }
        CartaoNotificacao {
            id: cartaoModoSeguro
            objectName: "faixaModoSeguro"
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 8 }
            height: implicitHeight
            titulo: "Atenção"
            texto: janela.backupRestaurado ? janela.fraseDoModoSeguro
                   : "Modo seguro. " + janela.fraseDoModoSeguro + " Vá a Configurações › Simultaneidade › Backup."
            BotaoCartao {
                objectName: "botaoRestaurarBackupModoSeguro"
                visible: text !== ""
                text: janela.botaoDoSeguro
                // Revisão 26 (achado 3): a faixa fica fora da pilha. Depois de acionado (clique ou Enter), o teclado
                // volta para as telas: o Esc continua voltando, o Enter não repete a ida e a tela nova recebe o
                // teclado. (Um focusPolicy só de Tab não mudava nada que se visse: a sabotagem M-101 sobreviveu.)
                onClicked: {
                    pilha.forceActiveFocus()
                    janela.guiarModoSeguro()
                }
            }
        }
    }

    StackView {
        id: pilha
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; top: faixaModoSeguro.bottom }
        // A orientação da navegação guiada fica no alto, no espaço dela.
        // A orientação da guia e o aviso rápido ficam no alto, cada um no seu espaço: as telas descem por eles.
        anchors.topMargin: guia.alturaNoAlto + aviso.alturaNoAlto
        Behavior on anchors.topMargin {
            NumberAnimation {
                id: animDescida
                duration: Tema.duracaoPosicao(140)
                easing.type: Easing.OutCubic
            }
        }
        focus: true

        pushEnter: Transition {
            NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Tema.duracaoEsmaecer(140) }
        }
        pushExit: Transition {
            NumberAnimation { property: "opacity"; from: 1; to: 0; duration: Tema.duracaoEsmaecer(100) }
        }
        popEnter: Transition {
            NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Tema.duracaoEsmaecer(140) }
        }
        popExit: Transition {
            NumberAnimation { property: "opacity"; from: 1; to: 0; duration: Tema.duracaoEsmaecer(100) }
        }
        replaceEnter: Transition {
            NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Tema.duracaoEsmaecer(140) }
        }
        replaceExit: Transition {
            NumberAnimation { property: "opacity"; from: 1; to: 0; duration: Tema.duracaoEsmaecer(100) }
        }

        // O Esc faz o mesmo que a seta à vista (dono, 07/11/2026): a do vão, quando há algo fixo nele; senão, a da tela, que
        // pode decidir antes com a função aoEsc. Um aviso não tem seta, e por isso não segura o Esc de quem quer sair da
        // tela. No Início não há para onde voltar: ali o Esc cuida dos avisos.
        Keys.onEscapePressed: (evento) => {
            const tela = pilha.currentItem
            if (tela?.objectName === "telaInicio" && !janela.temJanelinhaAberta
                    && !evento.isAutoRepeat && tela.limparBusca()) {
                evento.accepted = true
                return
            }
            const semSeta = pilha.depth === 1 && !(tela && typeof tela.aoEsc === "function")
            const noVao = janela.abismoServe && partida.item.aberto && !janela.temJanelinhaAberta
            if (noVao && janela.temFixo && (guia.frase !== "" || pilha.depth > 1)) {
                if (!evento.isAutoRepeat)
                    janela.setaDoVao()
            } else if (noVao && semSeta) {
                if (!evento.isAutoRepeat)
                    partida.item.escapar()
            } else {
                janela.retornar(false)
            }
            evento.accepted = true
        }
        // Android: o "voltar" do celular faz o mesmo que o Esc. Na primeira
        // tela, deixa o Android fechar o app (o backup é feito antes).
        Keys.onBackPressed: (evento) => {
            const tela = pilha.currentItem
            if ((tela && typeof tela.aoEsc === "function") || pilha.depth > 1)
                janela.retornar(false)
            else {
                evento.accepted = false
                return
            }
            evento.accepted = true
        }
    }

    // N6 (decisão do proprietário, 18/11/2026: "1a"). Quando a orientação da guia ou o aviso entram ou saem, as telas
    // descem ou voltam pela altura deles (um aviso de uma linha: 66 px, quase o passo das linhas de encomenda). Um
    // clique dado nesse instante caía em outra linha: o "Já pedi" marcava a encomenda vizinha (M-2 da revisão do VIS2).
    // Enquanto as telas se movem, e por um instante depois, o clique e o toque nelas são DESCARTADOS (não vão para
    // lugar nenhum). O teclado, a roda do mouse, o próprio aviso, a guia e as janelinhas continuam valendo.
    readonly property real descidaDasTelas: guia.alturaNoAlto + aviso.alturaNoAlto
    readonly property bool descidaAnimando: animDescida.running
    onDescidaDasTelasChanged: cliqueDescartado.restart()
    Timer {
        id: cliqueDescartado
        // A volta das telas (140 ms) e um instante depois (300 ms), o tempo de quem já ia clicar.
        interval: Tema.movimentoReduzido ? 300 : 440
    }
    // Decisão 2c do proprietário (18/11/2026, bug YVZ4), no escopo que ele
    // aprovou (ajuste depois do S1-R4 da revisão Sonnet): ignorar novos cliques
    // QUANDO A LISTA MUDA debaixo do ponteiro. O botão apertado guarda o ponto e
    // o registro da linha em que estava (registrarToqueNoBotao, no Botao). Logo
    // depois da operação gravada, se o registro que fica naquele ponto não é
    // mais o mesmo (a linha marcada saiu e a de baixo subiu para o lugar dela),
    // os botões (Botao) não aceitam o clique por 0,4 s. Gravação que não muda a
    // lista não bloqueia nada, e o bloqueio não pega a rolagem por gesto nem o
    // que não é botão.
    Timer {
        id: cliqueDescartadoNaLista
        interval: 400
    }
    readonly property bool descartandoCliqueNaLista: cliqueDescartadoNaLista.running
    // Para os testes (a premissa do tempo, linha TESTE_TOQUE_DEPOIS_DA_MUDANCA):
    // quantos ms depois de a mudança da lista ser vista chegou o último toque
    // num botão (-1: nenhum depois de uma mudança). Um 2º toque que o roteiro
    // mandou "logo depois" e que chega ao programa fora dos 0,4 s não prova
    // nada sobre o bloqueio: o resultado é inconclusivo por tempo.
    property real mudancaDaListaEm: 0
    property real toqueDepoisDaMudanca: -1
    // S2-R3 da conferência Sonnet: só com --textos-da-tela (os testes); o
    // programa de verdade não mede nada.
    function anotarToqueNoBotao() {
        if (textosDaTela && mudancaDaListaEm > 0)
            toqueDepoisDaMudanca = Date.now() - mudancaDaListaEm
    }
    // Para os testes: quantas vezes a lista mudou debaixo do ponteiro.
    property int listasQueMudaram: 0
    property var toqueNoBotao: null
    function registrarToqueNoBotao(botao) {
        let dentro = false
        for (let i = botao; i; i = i.parent)
            if (i === pilha) {
                dentro = true
                break
            }
        if (!dentro) {
            toqueNoBotao = null
            return
        }
        const p = botao.mapToItem(null, botao.width / 2, botao.height / 2)
        const item = itemDaLinha(botao)
        toqueNoBotao = { x: p.x, y: p.y, linha: linhaDe(botao), item: item, vista: vistaDe(item), quando: Date.now() }
    }
    // A ListView da linha (o item da linha fica no contentItem dela), ou null
    // (uma lista feita com Repeater).
    function vistaDe(item) {
        const v = item && item.parent ? item.parent.parent : null
        return v && typeof v.itemAt === "function" && typeof v.indexAt === "function" && v.contentItem === item.parent
            ? v : null
    }
    // O item da linha que está agora no ponto: numa ListView, pela própria
    // lista (itemAt, nas coordenadas do conteúdo); senão, descendo pelos itens.
    function linhaNoPonto(t) {
        if (t.vista) {
            const c = t.vista.contentItem
            if (!c)
                return null
            const p = c.mapFromItem(null, t.x, t.y)
            return t.vista.itemAt(p.x, p.y)
        }
        return itemDaLinha(itemNoPonto(t.x, t.y))
    }
    // O item da linha de lista (o 1º acima com um modelData que seja um
    // registro); null fora de lista.
    function itemDaLinha(item) {
        for (let i = item; i; i = i.parent)
            if (i.modelData && typeof i.modelData === "object")
                return i
        return null
    }
    // O registro da linha de lista em que o item está: o 1º acima dele com um
    // modelData que seja um registro (objeto), pelo identificador dele (id, chave ou
    // número; senão, o conteúdo). "" quando não está numa lista.
    function linhaDe(item) {
        for (let i = item; i; i = i.parent) {
            const m = i.modelData
            if (m && typeof m === "object") {
                if (m.id !== undefined)
                    return "id:" + m.id
                if (m.chave !== undefined)
                    return "chave:" + m.chave
                if (m.numero !== undefined)
                    return "numero:" + m.numero
                // A linha que embrulha o registro (ex.: { tipo, e } em O que comprar).
                for (const k in m)
                    if (m[k] && typeof m[k] === "object" && m[k].id !== undefined)
                        return k + ":" + m[k].id
                return JSON.stringify(m)
            }
        }
        return ""
    }
    // O item mais de dentro da pilha naquele ponto da janela.
    function itemNoPonto(x, y) {
        let item = pilha
        for (let k = 0; k < 200; k++) {
            const p = item.mapFromItem(null, x, y)
            const filho = item.childAt(p.x, p.y)
            if (!filho)
                return item
            item = filho
        }
        return item
    }
    Connections {
        target: Api
        function onGravou() {
            // T-02: garante um ciclo afterSynchronizing -> frameSwapped após toda gravação.
            janela.update()
            // Gravou com as janelinhas abertas (Metas, Categorias; a unidade apagada pela confirmação por cima da
            // "Unidade"): se a tela trocar, o recado não diz que nada foi feito nelas. Gravar não responde nenhuma: a
            // pergunta de fechar continua sendo um pedido de fechar (fecharJanelinhas), e a pergunta que tomar o lugar
            // de outra começa sem nada feito (Dialogo.prepararPergunta).
            for (const p of janela.janelinhasAbertas)
                if (janela.janelinhaViva(p) && p.feitoNela !== undefined)
                    p.feitoNela = true
            if (janela.toqueNoBotao && Date.now() - janela.toqueNoBotao.quando < 1500) {
                conferirLinhaDoToque.vezes = 0
                conferirLinhaDoToque.interval = janela.atrasoConferenciaTeste > 0 ? janela.atrasoConferenciaTeste : 25
                conferirLinhaDoToque.restart()
            }
        }
    }
    // Só para os testes (com --textos-da-tela): --atraso-conferencia-lista=N faz
    // a 1ª volta da conferência vir N ms depois da gravação, como numa máquina
    // lenta em que a janela fica ocupada e o 2º toque é atendido antes da
    // conferência (o caso K4 do telas_lista_que_muda). Sem a opção, 0: nada
    // muda.
    readonly property int atrasoConferenciaTeste: {
        if (!textosDaTela)
            return 0
        const a = Qt.application.arguments.find(x => x.startsWith("--atraso-conferencia-lista="))
        return a ? Math.max(0, parseInt(a.slice(a.indexOf("=") + 1)) || 0) : 0
    }
    // A lista se refaz depois da gravação (no próximo quadro; com o desenho
    // lento, pode levar mais). A conferência espera a linha naquele ponto ser
    // OUTRA instância (a lista já se refez) e só então compara o registro: o
    // mesmo, a lista não mudou (nada é bloqueado); outro, mudou (bloqueia).
    // Sem linha nenhuma no ponto, espera a lista se refazer; se continuar sem
    // linha até o fim (a linha sumiu e nada ficou no lugar), conta como mudou.
    // Se a mesma instância continua lá até o fim, a lista não se refez: não
    // mudou. null = ainda não dá para dizer.
    function mudouALinhaDoToque(t, fim) {
        // S2-R1 da conferência Sonnet: a lista já não existe (a tela saiu da
        // pilha antes de a conferência terminar). Não há o que conferir: não
        // mudou debaixo do ponteiro.
        if (t.vista && !t.vista.contentItem)
            return false
        const item = linhaNoPonto(t)
        if (item && item === t.item)
            return fim ? false : null
        if (item)
            return linhaDe(item) !== t.linha
        return fim ? true : null
    }
    function concluirConferenciaDoToque(mudou) {
        conferirLinhaDoToque.stop()
        toqueNoBotao = null
        if (mudou) {
            listasQueMudaram++
            mudancaDaListaEm = Date.now()
            cliqueDescartadoNaLista.restart()
        }
    }
    readonly property bool conferindoLinhaDoToque: conferirLinhaDoToque.running
    // Um novo toque num botão enquanto a conferência ainda espera (numa
    // máquina lenta, o 2º toque pode ser atendido antes da 1ª volta do relógio
    // e cair na linha que subiu; o K4 prova esse caso). O botão pergunta
    // AQUI, na hora do toque: a lista já trocada é posta em ordem
    // (forceLayout) e o registro naquele ponto é comparado. Mudou: o bloqueio
    // começa e o toque é descartado (true). Não mudou, ou a lista ainda não
    // se refez: o toque passa (false).
    function conferirToqueAgora() {
        if (!conferirLinhaDoToque.running)
            return false
        const t = toqueNoBotao
        if (!t || t.linha === "") {
            concluirConferenciaDoToque(false)
            return false
        }
        // S2-R1: um erro aqui não pode deixar os botões mortos. A conferência
        // termina como "não mudou" e o toque passa (falha aberta).
        try {
            if (t.vista && t.vista.contentItem && typeof t.vista.forceLayout === "function")
                t.vista.forceLayout()
            const mudou = mudouALinhaDoToque(t, false)
            if (mudou === null)
                return false
            concluirConferenciaDoToque(mudou)
            return mudou
        } catch (e) {
            console.warn("Rustinho: a conferência da lista falhou e foi encerrada: " + e)
            concluirConferenciaDoToque(false)
            return false
        }
    }
    Timer {
        id: conferirLinhaDoToque
        interval: 25
        repeat: true
        property int vezes: 0
        onTriggered: {
            interval = 25
            const t = janela.toqueNoBotao
            if (!t || t.linha === "") {
                janela.concluirConferenciaDoToque(false)
                return
            }
            vezes++
            // S2-R1: um erro não pode deixar a conferência rodando para sempre
            // (com ela, a área de cada botão fica ligada).
            try {
                const mudou = janela.mudouALinhaDoToque(t, vezes >= 24)
                if (mudou !== null)
                    janela.concluirConferenciaDoToque(mudou)
            } catch (e) {
                console.warn("Rustinho: a conferência da lista falhou e foi encerrada: " + e)
                janela.concluirConferenciaDoToque(false)
            }
        }
    }
    readonly property bool descartandoCliqueNoMovimento: cliqueDescartado.running
    readonly property bool descartandoClique: cliqueDescartado.running || cliqueDescartadoNaLista.running
                                              || (partida.item !== null && partida.item.descartando)
    readonly property bool temJanelinhaAberta: janelinhasAbertas.length > 0
    // BUG-20261120-TJ8X: enquanto qualquer janelinha modal estiver aberta, intercepta
    // ponteiro/TapHandler sobre a pilha (sem desabilitar a pilha, pois as janelinhas são
    // filhas das telas e renderizam no Overlay).
    Item {
        objectName: "escudoDeJanelinha"
        anchors.fill: pilha
        z: 900
        visible: janela.temJanelinhaAberta
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            hoverEnabled: true
        }
        TapHandler {
            acceptedButtons: Qt.AllButtons
            grabPermissions: PointerHandler.CanTakeOverFromAnything
        }
    }
    MouseArea {
        objectName: "cliqueDescartadoNoMovimento"
        anchors.fill: pilha
        // Só a N6 (as telas se movendo). A 2c fica nos botões (Botao).
        enabled: cliqueDescartado.running
        acceptedButtons: Qt.AllButtons
        // Segura o clique (o pressionar e o soltar) e não faz nada com ele.
    }

    // T047 (decisão do proprietário de 18/11, sobre a tela Painel no
    // emulador): quantas setas de voltar estão visíveis agora (telas e
    // janelinhas). No Android, o programa diz isso no registro do sistema
    // depois de cada tela pronta, para o teste do emulador conferir sem
    // depender da árvore de acessibilidade; nos testes do computador, vai na
    // leitura dos textos (TESTE_SETAS_VISIVEIS). Só a contagem, nada dos dados.
    function setasVisiveis() {
        let n = 0
        function andar(item) {
            if (!item || !item.visible || item.opacity === 0)
                return
            if (item.objectName === "setaDeRetorno")
                n++
            for (let i = 0; i < item.children.length; i++)
                andar(item.children[i])
        }
        let raiz = janela.contentItem
        while (raiz.parent)
            raiz = raiz.parent
        andar(raiz)
        return n
    }
    Timer {
        id: contarSetasNoRegistro
        interval: 1500
        // Pelo mesmo caminho da "tela pronta" (o qInfo do diagnóstico, que o
        // android/testar.sh já lê): "tela pronta: TelaPecas · setas visíveis: 0".
        // O nome da tela continua o primeiro (o tela_atual do teste só lê ele).
        onTriggered: if (pilha.currentItem && typeof diagnostico !== "undefined")
                         diagnostico.telaPronta(String(pilha.currentItem).split("(")[0].split("_")[0]
                                                + " · setas visíveis: " + janela.setasVisiveis())
    }

    // F11 (NCG-3, 0.9.19-dev.1): ir para a busca de peças de qualquer tela preservando
    // o estado exato da tela de origem (foco, cursor, guia e validação) para retorno
    // sem banner de origem. Em Peças e no Início, foca a busca da própria tela.
    Shortcut {
        sequence: "F11"
        enabled: !!janela.estado.usuario
                 && !espera.visible
                 && !dialogo.opened
                 && !pedirGerente.opened
                 && !perguntaDescartarDesativado.opened
                 && !janela.temJanelinhaAberta
        onActivated: {
            const tela = pilha.currentItem
            if (!tela)
                return
            if (tela.objectName === "telaInicio") {
                Qt.callLater(tela.focarBusca)
                return
            }
            if (tela.objectName === "telaPecas") {
                if (typeof tela.focarBusca === "function")
                    tela.focarBusca()
                return
            }
            janela.abrirBuscaLivreF11()
        }
    }

    // Backup do dia: confere de tempos em tempos (o trabalho roda em
    // segundo plano, sem travar o caixa).
    Timer {
        interval: 60 * 1000
        running: true
        onTriggered: {
            Api.chamar("backup_automatico")
            interval = 5 * 60 * 1000
            restart()
        }
    }

    // E7-2 (A4 da R1 da 008): o cofre contínuo no Google Drive, a cada minuto,
    // com o temporizador próprio (o do backup do dia passa a 5 min). O núcleo
    // pula a volta enquanto espera depois de uma falha.
    Timer {
        objectName: "temporizadorDoCofre"
        interval: 60 * 1000
        running: true
        repeat: true
        onTriggered: Api.chamar("backup_cofre")
    }

    // Ao fechar: faz o backup (se o último tem mais de meia hora) e fecha.
    // REC-6 / ES-1: se houver operação crítica em andamento (venda, recebimento,
    // importação, backup ou restauração), pede confirmação explicando o que está em
    // andamento e quando dá para cancelar com segurança, sem jamais prender a janela
    // indefinidamente.
    property bool podeFechar: false
    property string comandoCriticoSimulado: ""
    property var avaliacaoFechamentoAtual: null
    // A resposta da pergunta de fechar que está aberta. Se a tela troca antes da resposta, o pedido de fechar não se
    // perde (fecharJanelinhas).
    property var perguntaDeFechar: null
    // A pergunta de fechar ainda sem resposta deu lugar a outra (Dialogo.perguntaTrocada): o pedido de fechar vale quando
    // a outra fechar.
    property bool fecharDepoisDaPergunta: false
    // Os dados da loja estão abrindo: podem estar sendo atualizados, com cópia de segurança. O pedido de fechar vale na
    // primeira vez: fica anotado, a tela diz que o Rustinho está fechando, e ele fecha quando a abertura termina.
    property bool abrindo: false
    property bool fecharAoAbrir: false
    // O pedido de fechar refeito na tela nova espera a pessoa ler o aviso que passa sozinho ("Backup restaurado…").
    property bool fecharQuandoOAvisoPassar: false
    readonly property bool avisoPassando: (aviso.ativo && !aviso.fica) || filaDoAbismo.passageiros > 0
    onAvisoPassandoChanged: if (fecharQuandoOAvisoPassar) fecharDepoisDoAviso()
    function fecharDepoisDoAviso() {
        fecharQuandoOAvisoPassar = avisoPassando
        if (!avisoPassando)
            close()
    }
    // Sem loja aberta, não há o que guardar.
    function fecharSemLojaAberta() {
        podeFechar = true
        close()
    }

    // Revisão 11, 3.2: a pessoa aceitou fechar sem guardar o que não passou; vale só para este fechamento.
    property bool perdaAceitaAoFechar: false
    function fecharComBackup(aceitouPerda) {
        if (aceitouPerda !== true
                && !guardarAntesDeSair("Parte do preenchimento não pôde ser guardada e será perdida ao fechar.",
                                       "Fechar sem guardar", () => janela.fecharComBackup(true)))
            return
        fechando.visible = true
        esperaFechar.start()
    }

    function tentarFecharJanela(fechar, avisouDoCodigo) {
        // 010 (T024b, AQ-14): o "Fechar o Rustinho" da tela de erro fecha na hora, sem backup nem comando (não há
        // serviço aberto). A marca só vale com a tela de erro: com o Rustinho aberto, o fechamento de sempre.
        if (janela.fecharSemBackup && janela.erroGeral !== "") return true
        // O pedido novo toma o lugar do que estava esperando (a pergunta de fechar ainda aberta, ou a que deu lugar a
        // outra): tudo é conferido outra vez, e a pergunta que ele abrir no lugar não refaz o pedido de antes.
        fecharDepoisDaPergunta = false
        perguntaDeFechar = null
        // Com `ocupado` falso, a abertura não começou e ninguém avisaria o fim: segue o fechamento de sempre.
        if (janela.abrindo && !podeFechar && Sistema.ocupado()) {
            if (fechar)
                fechar.accepted = false
            janela.fecharAoAbrir = true
            espera.texto = "Fechando o Rustinho…"
            return false
        }
        // Revisão 34, B-28: o código de recuperação ainda na tela não se perde sem aviso (ele não aparece outra vez).
        if (codigoDeRecuperacao.visible && !podeFechar && avisouDoCodigo !== true) {
            if (fechar)
                fechar.accepted = false
            confirmar("Você anotou o código de recuperação?",
                      "Ele não aparece outra vez. Se fechar agora sem anotar, ele se perde.",
                      "Fechar mesmo assim", () => janela.tentarFecharJanela(null, true), "perigo")
            perguntaDeFechar = dialogo.aoConfirmar
            return false
        }
        // Ainda é possível desistir na conferência dos rascunhos ou na falha do backup.
        // O núcleo entrega o código uma vez só. Limpar apenas quando a janela de fato vai fechar.
        if (podeFechar || estado.primeiraVez) {
            if (codigoDeRecuperacao.visible) {
                codigoDeRecuperacao.codigo = ""
                codigoDeRecuperacao.matriz = []
                codigoDeRecuperacao.close()
            }
            if (avisouDoCodigo === true)
                fecharSemLojaAberta()
            return true
        }
        if (fechar)
            fechar.accepted = false
        const aceitouPerda = perdaAceitaAoFechar
        perdaAceitaAoFechar = false
        const cmdAtivo = Api.comandoAtivo() || comandoCriticoSimulado || (espera.visible ? "operacao_em_andamento" : "")
        const comRascunho = aceitouPerda ? null : telaComRascunhoNaPilha()
        const falhaNaConferencia = comRascunho === undefined
        const temRascunho = comRascunho !== null && !falhaNaConferencia
        if (!aceitouPerda
                && !guardarAntesDeSair(
                    falhaNaConferencia
                    ? "Não foi possível conferir todo o preenchimento. Se fechar agora, as alterações que não ficaram guardadas serão perdidas."
                    : "Parte do preenchimento não pôde ser guardada e será perdida ao fechar.",
                    "Fechar sem guardar", () => {
                        janela.perdaAceitaAoFechar = true
                        janela.close()
                    }, falhaNaConferencia))
            return false
        // Com a perda já aceita, o rascunho não entra de novo na pergunta: ela diria "já está guardado" sobre o que
        // não pôde ser guardado. Uma gravação ainda em curso continua sendo perguntada.
        let r = Api.chamar("trabalho_fechamento_avaliar", {
            comandoAtivo: cmdAtivo,
            telaAtiva: !aceitouPerda && comRascunho && comRascunho.nomeNaNavegacao ? comRascunho.nomeNaNavegacao : "",
            temRascunhoAberto: temRascunho && !aceitouPerda
        })
        if (!r.ok && (cmdAtivo !== "" || Sistema.ocupado()))
            r = { ok: true, dados: fechamentoComOperacaoRodando(cmdAtivo) }
        if (r.ok && r.dados && r.dados.emAndamento) {
            avaliacaoFechamentoAtual = r.dados
            confirmar(
                r.dados.titulo || "Operação em andamento",
                r.dados.explicacao || "",
                r.dados.textoSair || "Sair mesmo assim",
                () => {
                    janela.comandoCriticoSimulado = ""
                    janela.fecharComBackup(aceitouPerda)
                },
                "perigo"
            )
            perguntaDeFechar = dialogo.aoConfirmar
            return false
        }
        if (temMudancaSemSalvarNaPilha()) {
            confirmar("Há mudanças sem salvar",
                      "O que foi mudado nesta tela e ainda não foi salvo se perde ao fechar. Sair mesmo assim?",
                      "Sair sem salvar", () => janela.fecharComBackup(aceitouPerda), "perigo")
            return false
        }
        fecharComBackup(aceitouPerda)
        return false
    }

    onClosing: (fechar) => {
        fecharQuandoOAvisoPassar = false
        tentarFecharJanela(fechar)
    }
    Timer {
        id: esperaFechar
        interval: 150
        onTriggered: {
            const r = Api.chamar("backup_ao_fechar")
            if (!r.ok) {
                fechando.visible = false
                const motivo = Sistema.ocupado() ? "Ainda há uma operação em andamento. Aguarde e tente de novo." : r.erro || ""
                janela.confirmarComOutro("A cópia de segurança não foi feita",
                    (motivo + " O que você já salvou continua neste computador.").trim(),
                    "Fechar sem cópia", () => {
                        if (janela.estado.usuario?.id && !Sistema.ocupado())
                            Api.chamar("sair")
                        janela.podeFechar = true
                        janela.close()
                    },
                    "Tentar de novo", () => janela.fecharComBackup(false))
                return
            }
            janela.podeFechar = true
            janela.close()
        }
    }
    Rectangle {
        id: fechando
        visible: false
        anchors.fill: parent
        color: Tema.fundo
        opacity: 0.96
        z: 100
        MouseArea { anchors.fill: parent }
        Text {
            anchors.centerIn: parent
            text: "Guardando o backup antes de fechar…"
            width: parent.width - 32
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
            color: Tema.tinta
            font.family: Tema.titulo
            font.weight: Font.Bold
            font.pixelSize: 30
        }
    }

    // T121. Uma autorização visual acompanha a sessão sem conceder acesso às telas.
    readonly property var todosDoOlho: ["custos_ficha", "financeiro", "resultados", "comissao"]
    readonly property var contextoOlho: {
        const item = pilha.currentItem
        if (!item || !estado.usuario)
            return {tela:"", grupos:[]}
        const tela = String(item).split("(")[0].split("_QML")[0]
        const secao = item.secao || ""
        switch (tela) {
        case "TelaPeca": {
            const grupos = item.verCustos ? ["custos_ficha"] : []
            if (item.mostraTaxa)
                grupos.push("comissao")
            return {tela:item.servico ? "servico" : "peca", grupos,
                    taxaVazia:item.mostraTaxa && !item.temTaxaVisivel}
        }
        case "TelaFinanceiro": return {tela:"financeiro/" + secao, grupos:item.comValores ? ["financeiro"] : []}
        case "TelaPainel":
            return {tela:"painel/" + secao, grupos:(item.comValores ? ["resultados"] : [])
                .concat(item.comFinanceiro ? ["financeiro"] : [])}
        case "TelaEstoque":
            if (["comprar","parados","vendidos"].includes(secao))
                return {tela:"estoque/" + secao, grupos:item.comResultados ? ["resultados"] : []}
            break
        case "TelaConfiguracoes":
            if ((secao === "vendas" || item.conferindoLucros) && item.config?.verLucro)
                return {tela:"configuracoes/tabelas", grupos:["resultados"]}
            if (secao === "comissao")
                return {tela:"configuracoes/comissao", grupos:["comissao"]}
            if (secao === "historico")
                return {tela:"configuracoes/historico", grupos:item.gruposHistorico || []}
            break
        // A conferência de custos na compra é livre (D-09). Não é um relatório.
        case "TelaCaixa":
            if (item.parte === "resumo" && (!item.noHistorico || item.anterior)
                    && item.exibido?.movimentos?.some(m => m.comissao))
                return {tela:"caixa", grupos:["comissao"]}
            break
        case "TelaInicio": return {tela:"inicio", grupos:item.gruposDoOlho || []}
        }
        return {tela:"", grupos:[]}
    }
    property int aberturaNoNucleo: -1
    property bool olhoEmTransito: false
    function definirGrupos(contexto) {
        Tema.gruposDaTela = contexto.grupos
        // Em telas mistas, cada bloco indica a origem de seus valores.
        const t = contexto.tela
        Tema.grupoDeValores = t.startsWith("financeiro/") ? "financeiro"
            : t.startsWith("painel/") || t.startsWith("estoque/") || t === "configuracoes/tabelas" ? "resultados"
            : t === "configuracoes/comissao" ? "comissao" : ""
    }
    function cobrirAgora() {
        if (typeof Sistema.cobrir_olho === "function")
            Sistema.cobrir_olho()
        Tema.gruposLiberados = []
        if (!Tema.protegidos || Tema.avisoOlho)
            Tema.cobrirProtegidos()
    }
    function conferirOlho(abrindo) {
        if (olhoEmTransito || (!abrindo && Tema.oculto) || !estado.usuario)
            return
        if (Api.comandoAtivo() || espera.visible) {
            Tema.gruposLiberados = []
            return
        }
        const geracao = Tema.geracaoOlho
        const contexto = contextoOlho
        const abrir = abrindo || aberturaNoNucleo !== geracao
        olhoEmTransito = true
        // Um campo vazio precisa de permissão para editar, mas não revelou dado.
        // O primeiro valor, inclusive zero, muda o contexto e passa pela auditoria.
        const exibidos = contexto.taxaVazia ? contexto.grupos.filter(g => g !== "comissao") : contexto.grupos
        const r = Api.chamar("olho_privacidade", {operacao: abrir ? "abrir" : "mostrar",
                            geracao:geracao, tela:contexto.tela, grupos:exibidos})
        olhoEmTransito = false
        if (geracao !== Tema.geracaoOlho || (!abrindo && Tema.oculto))
            return
        definirGrupos(contexto)
        if (!r.ok || !Array.isArray(r.dados?.protegidos) || !Array.isArray(r.dados?.liberados)) {
            Tema.gruposProtegidos = todosDoOlho
            cobrirAgora()
            return
        }
        aberturaNoNucleo = geracao
        Tema.gruposProtegidos = r.dados.protegidos
        Tema.gruposLiberados = contexto.taxaVazia && (r.dados.autorizado || !r.dados.protegidos.includes("comissao"))
            ? r.dados.liberados.concat("comissao") : r.dados.liberados
        if (r.dados.autorizado && Sistema.olho_restante_ms() > 0)
            Tema.revelarOlho(geracao)
        else if (!Tema.protegidos && !abrindo && r.dados.protegidos.length)
            cobrirAgora()
    }
    onContextoOlhoChanged: {
        Tema.gruposLiberados = []
        definirGrupos(contextoOlho)
        if (!Tema.oculto)
            conferirOlho(false)
    }
    function liberarProtegidos(depois) {
        if (Tema.oculto || pedirGerente.opened || !estado.usuario)
            return
        const geracao = Tema.geracaoOlho
        const origem = pilha.currentItem
        const tela = contextoOlho.tela
        pedirGerente.consultar("olho", "", () => {
            if (!Tema.oculto && geracao === Tema.geracaoOlho) {
                conferirOlho(false)
                if (depois && origem === pilha.currentItem && tela === contextoOlho.tela)
                    depois()
            }
        })
        pedirGerente.desistiu = () => {
            if (!Tema.oculto && geracao === Tema.geracaoOlho) {
                Tema.cobrirProtegidos()
                cobrirAgora()
                conferirOlho(false)
            }
        }
    }
    Connections {
        target: Tema
        function onPrepararOlho() { janela.conferirOlho(true) }
        function onPedirRevelacao(depois) { janela.liberarProtegidos(depois) }
        function onFecharOlho() {
            const anterior = janela.aberturaNoNucleo
            janela.aberturaNoNucleo = -1
            if (typeof Sistema.cobrir_olho === "function")
                Sistema.cobrir_olho()
            if (anterior > 0 && janela.estado.usuario && !Api.comandoAtivo())
                Api.chamar("olho_privacidade", {operacao:"fechar", geracao:anterior})
            if (pedirGerente.opened && pedirGerente.acao === "olho")
                pedirGerente.close()
        }
    }
    Timer {
        interval: 100
        repeat: true
        running: !Tema.oculto && !Tema.protegidos && janela.aberturaNoNucleo > 0
        onTriggered: {
            const restante = Sistema.olho_restante_ms()
            if (restante <= 0) {
                janela.cobrirAgora()
                janela.conferirOlho(false)
            } else {
                Tema.avisoOlho = restante <= 5000
            }
        }
    }
    Timer {
        interval: 1000
        repeat: true
        running: !Tema.oculto && !!janela.estado.usuario && janela.contextoOlho.grupos.length > 0
        onTriggered: if (!Api.comandoAtivo()) janela.conferirOlho(false)
    }

    // F12, clique e teclado usam o mesmo controle.
    Shortcut {
        sequence: "F12"
        autoRepeat: false
        enabled: !!janela.estado.usuario && janela.janelinhasAbertas.length === 0
        onActivated: Tema.trocarOlho()
    }

    // Para os testes das telas (app/testes): rustinho --textos-da-tela.
    // Ctrl+Shift+F12 escreve na saída cada texto que está na tela e onde
    // (sem senhas: os campos de senha dão os pontinhos). Sem a opção, nada.
    readonly property bool textosDaTela: Qt.application.arguments.indexOf("--textos-da-tela") >= 0
    // A15 (0.9.18), também só com a opção dos testes: --celular desenha as
    // telas como no celular (Tema.celular, numa tela virtual) e --medir-toque
    // acrescenta a área de toque de cada controle (linhas TOQUE:) e o
    // retângulo de cada texto (linhas RET:).
    readonly property bool medirToque: textosDaTela && Qt.application.arguments.indexOf("--medir-toque") >= 0
    // P6 / T021 (0.9.19-dev.1): telemetria de movimento somente nos testes (--medir-movimento).
    readonly property bool medirMovimento: textosDaTela && Qt.application.arguments.indexOf("--medir-movimento") >= 0
    Shortcut {
        sequence: "Ctrl+Shift+F12"
        enabled: janela.textosDaTela
        context: Qt.ApplicationShortcut
        onActivated: janela.escreverTextos()
    }
    Shortcut {
        sequence: "Ctrl+Shift+F11"
        enabled: janela.textosDaTela
        context: Qt.ApplicationShortcut
        onActivated: janela.close()
    }
    // T024c (RCOP; D18 e S-12 da 016): o que tem a marca segredoNoDespejo (nele ou num pai) sai mascarado no despejo
    // dos testes, nas linhas de texto, RET: e TOQUE:. A máscara mantém a forma (os hífens dos grupos).
    function emSegredo(o) {
        for (let p = o; p; p = p.parent)
            if (p.segredoNoDespejo === true)
                return true
        return false
    }
    function mascarar(t) {
        return String(t).replace(/[0-9A-Za-z]/g, "•")
    }
    // O despejo diz onde a pessoa vê cada coisa. Só muda alguma conta com o abismo carregado: com ele aberto, o que fica
    // embaixo do corte aparece mais baixo do que está por dentro, e o que o corte atravessa aparece mais alto.
    // Com uma janelinha no vão, só o que é da tela muda de lugar: `lendoATela` diz que é dela que se fala.
    property bool lendoATela: false
    function yVisto(y, depois) {
        return partida.item ? partida.item.visto(y, depois, lendoATela) : y
    }
    function alturaVista(y, altura) {
        return partida.item ? yVisto(y + altura, true) - yVisto(y) : altura
    }
    function escreverTextos() {
        const linhas = []
        // 016 T052: as linhas ACESSIVEL das faixas vão para o fim, depois de todos os textos: elas repetem o título, e
        // os roteiros que procuram um texto pelo começo da lista acham primeiro o texto da tela, não esta linha.
        // @prova leitura
        const acessiveis = []
        function andar(item) {
            if (!item || !item.visible || item.opacity === 0)
                return
            // Sem texto (o quadrado de uma notificação, a seta sozinha de uma
            // janelinha): o nome acessível.
            let t = item.displayText !== undefined ? item.displayText
                  : item.text !== undefined ? item.text : item.nomeAcessivel
            if ((typeof t !== "string" || t.trim() === "") && typeof item.nomeAcessivel === "string")
                t = item.nomeAcessivel
            if (typeof t === "string" && t.trim() !== "") {
                const p = item.mapToItem(null, item.width / 2, item.height / 2)
                const visto = janela.emSegredo(item) ? janela.mascarar(t) : t
                linhas.push(Math.round(p.x) + "\t" + Math.round(janela.yVisto(p.y)) + "\t"
                            + visto.replace(/\s+/g, " ").trim())
                // No roteiro de teclado, identificar o rótulo do Campo com foco só pela posição.
                if (janela.activeFocusItem && item.parent && item.parent.entrada === janela.activeFocusItem
                        && item !== janela.activeFocusItem && item.parent.rotulo === t)
                    linhas.push(Math.round(p.x) + "\t" + Math.round(janela.yVisto(p.y)) + "\tTESTE_ROTULO_COM_FOCO")
                // 016 T011 (rod16b): um texto que um pai com recorte (clip) esconde inteiro, como o item que a lista
                // deixa pronto abaixo da parte à vista. A linha do texto continua igual; esta só diz que ele não aparece.
                for (let a = item.parent; a; a = a.parent) {
                    if (!a.clip)
                        continue
                    const c = a.mapToItem(null, 0, 0)
                    if (p.x < c.x || p.x > c.x + a.width || p.y < c.y || p.y > c.y + a.height) {
                        linhas.push("0\t0\tRECORTE:" + Math.round(p.x) + "," + Math.round(janela.yVisto(p.y)))
                        break
                    }
                }
            }
            // Itens com nome (a seta de retorno, a busca da Início): onde estão
            // e o tamanho, para os testes conferirem o lugar (0.9.18).
            // @prova item
            if (item.objectName !== "") {
                const q = item.mapToItem(null, 0, 0)
                const meioVisto = Math.round(janela.yVisto(q.y + item.height / 2))
                const visto = [q.x, janela.yVisto(q.y), item.width, janela.alturaVista(q.y, item.height)]
                linhas.push(Math.round(q.x + item.width / 2) + "\t" + meioVisto + "\tGEO:"
                            + item.objectName + ":" + visto.map(Math.round).join(","))
                // 016 T060 (T-60, T-61): o título do topo, com o centro da 1ª linha, o número de linhas, o corte
                // com "…" e o texto. TITULO:x,y,largura,altura|centro da 1ª linha|linhas|cortado|texto
                if (item.objectName === "tituloDoTopo" && item.lineCount !== undefined) {
                    const linhasDoTitulo = Math.max(1, item.lineCount)
                    const alturaDaLinha = item.contentHeight / linhasDoTitulo
                    const meio = janela.yVisto(q.y + item.topPadding + alturaDaLinha / 2)
                    linhas.push(Math.round(q.x + item.width / 2) + "\t" + meioVisto + "\tTITULO:"
                                + visto.map(Math.round).join(",") + "|" + Math.round(meio)
                                + "|" + item.lineCount + "|" + (item.truncated ? 1 : 0) + "|"
                                + String(item.text).replace(/\s+/g, " ").trim())
                }
                // 016 T010 (T-30 a T-35): a rolagem das listas com nome. ROLAGEM:nome:contentY,contentHeight,altura,
                // originY,no fim (1/0),itens (count; -1 quando não é ListView)
                // 016 T050 (T-40, T-48, T-51; T2-16): as cores de quem tem nome, lidas do próprio item (não da foto).
                // COR:nome:cor|cor da borda|largura da borda|paradas do degradê (separadas por vírgula)
                if (item.color !== undefined) {
                    const g = item.gradient && typeof item.gradient === "object" && item.gradient.stops
                            ? Array.from(item.gradient.stops).map(st => String(st.color)).join(",") : ""
                    linhas.push("0\t0\tCOR:" + item.objectName + ":" + String(item.color) + "|"
                                + (item.border ? String(item.border.color) + "|" + item.border.width : "|") + "|" + g)
                }
                // 016 T052 (T-47): como o leitor de tela anuncia as faixas. ACESSIVEL:nome:papel|nome acessível
                if (item.objectName.startsWith("faixa") && item.Accessible)
                    acessiveis.push("0\t0\tACESSIVEL:" + item.objectName + ":" + item.Accessible.role + "|"
                                + String(item.Accessible.name || "").replace(/\s+/g, " ").trim())
                // TEXTO:nome:linhas|cortado|formato (Text.PlainText = 0)|máximo de linhas
                if (item.lineCount !== undefined && item.truncated !== undefined && item.textFormat !== undefined)
                    linhas.push("0\t0\tTEXTO:" + item.objectName + ":" + item.lineCount + "|" + (item.truncated ? 1 : 0)
                                + "|" + item.textFormat + "|" + item.maximumLineCount)
                // ICONE:nome:qual (o nome do Icone.qml ou a fonte da imagem)|cor|largura|altura
                if ((item.nome !== undefined && item.cor !== undefined) || (item.source !== undefined && item.sourceSize !== undefined))
                    linhas.push("0\t0\tICONE:" + item.objectName + ":" + String(item.nome !== undefined ? item.nome : item.source)
                                + "|" + (item.cor !== undefined ? String(item.cor) : "") + "|" + Math.round(item.width) + "|"
                                + Math.round(item.height))
                // T-30/31. Medir o quadro e a última linha reais, mesmo sem nome no delegado.
                if (item instanceof ListView) {
                    const registrar = (tipo, alvo) => {
                        const p = alvo.mapToItem(null, 0, 0)
                        linhas.push("0\t0\tTESTE_" + tipo + ":" + item.objectName + ":"
                                    + [p.x, janela.yVisto(p.y), alvo.width, janela.alturaVista(p.y, alvo.height)].map(Math.round).join(","))
                    }
                    const ultima = item.count ? item.itemAtIndex(item.count - 1) : null
                    if (ultima && ultima.visible)
                        registrar("ULTIMA", ultima)
                    for (let pai = item.parent; pai; pai = pai.parent) {
                        if (pai instanceof QuadroDaLoja || pai instanceof SuperficieCartao) {
                            registrar(pai instanceof QuadroDaLoja && pai.compacto ? "COMPACTO" : "QUADRO", pai)
                            break
                        }
                    }
                }
                if (item.contentY !== undefined && item.contentHeight !== undefined && item.atYEnd !== undefined)
                    linhas.push("0\t0\tROLAGEM:" + item.objectName + ":"
                                + [item.contentY, item.contentHeight, item.height, item.originY].map(Math.round).join(",")
                                + "," + (item.atYEnd ? 1 : 0) + "," + (item.count !== undefined ? item.count : -1))
            }
            if (janela.medirToque)
                medir(item, linhas)
            // T022 (016, D16): dentro de um item com a marca de segredo o despejo não desce. O QR do código de
            // recuperação (MatrizQr) sai só no GEO: dele, que diz que ele existe e o tamanho; os módulos não saem.
            if (item.segredoNoDespejo === true)
                return
            if (item === janela.contentItem)
                janela.lendoATela = true
            for (let i = 0; i < item.children.length; i++)
                andar(item.children[i])
            if (item === janela.contentItem)
                janela.lendoATela = false
        }
        // A raiz da janela: as telas e, por cima, as janelinhas (senha do
        // gerente, painéis, janela de arquivos). Sobe até o topo: no Qt 6.8 é o
        // pai do contentItem; em versões mais novas (6.12) há um nível a mais,
        // e sem isto as janelinhas ficavam fora da lista.
        let raiz = janela.contentItem
        while (raiz.parent)
            raiz = raiz.parent
        andar(raiz)
        for (const a of acessiveis)
            linhas.push(a)
        // TESTE_PILHA é consumido pelo teste visual da Etapa 1 (caso F) para
        // confirmar que Fiscal → Loja reutiliza Configurações sem empilhar outra tela.
        linhas.push("0\t0\tTESTE_PILHA:" + pilha.depth)
        // 016 T038 (E-01g, T-03b; M-43, M-27d): o que a tela de cima tem no modelo, quando ela diz (o assistente de
        // pendências: "<página>:<linhas no modelo>|<total>|<marcadas>|<nomes mudados>|<desmarcadas>").
        if (pilha.currentItem && typeof pilha.currentItem.modeloParaTeste === "function")
            linhas.push("0\t0\tMODELO:" + pilha.currentItem.modeloParaTeste())
        // N6 e YVZ4 (18/11/2026): os roteiros esperam o fim do instante em que
        // o clique é descartado antes de clicar. Só para os testes.
        linhas.push("0\t0\tTESTE_CLIQUE_DESCARTADO:" + (janela.descartandoClique ? 1 : 0))
        linhas.push("0\t0\tTESTE_LISTA_MUDOU:" + janela.listasQueMudaram)
        linhas.push("0\t0\tTESTE_TOQUE_DEPOIS_DA_MUDANCA:" + Math.round(janela.toqueDepoisDaMudanca))
        // Com o abismo ligado, é da pílula do aviso mais novo que estas linhas falam.
        const noAbismo = janela.abismoServe
        linhas.push("0\t0\tTESTE_AVISO_FECHADO:" + (noAbismo ? filaDoAbismo.fechadoPor : aviso.fechadoPor))
        // 016 T050 (T-40, T-43, T-51; T2-16): o aviso curto. AVISO:x,y,largura,altura|ativo|tipo|opacidade e
        // ACESSIVEL:aviso:papel (o número do Qt; TESTE_PAPEL_ALERTA dá o do AlertMessage)|nome acessível
        {
            const pilulas = noAbismo && partida.item.pilulas ? partida.item.pilulas() : []
            const quem = pilulas.length > 0 ? pilulas[pilulas.length - 1] : aviso
            const ativo = noAbismo ? pilulas.length > 0 : aviso.ativo
            const q = quem.mapToItem(null, 0, 0)
            linhas.push("0\t0\tAVISO:" + [q.x, janela.yVisto(q.y), quem.width, janela.alturaVista(q.y, quem.height)]
                        .map(Math.round).join(",") + "|"
                        + (ativo ? 1 : 0) + "|" + quem.tipo + "|" + quem.opacity.toFixed(2))
            // Só com o aviso à vista: o nome guarda o último texto, e os roteiros que esperam um texto sumir da tela
            // (como "Copiado.") o achariam aqui depois do aviso fechado.
            if (ativo)
                linhas.push("0\t0\tACESSIVEL:aviso:" + quem.Accessible.role + "|"
                            + String(quem.Accessible.name || "").replace(/\s+/g, " ").trim())
            linhas.push("0\t0\tTESTE_PAPEL_ALERTA:" + Accessible.AlertMessage)
            linhas.push("0\t0\tTESTE_ARTE:" + (papelDeParede.figuraAVista ? 1 : 0) + "|"
                        + (papelDeParede.figuraPronta ? 1 : 0) + "|" + papelDeParede.nomeDaFigura)
            linhas.push("0\t0\tTESTE_FUNDO:" + String(Tema.fundo) + "|" + Tema.tema)
        }
        // O abismo de teste: TESTE_ABISMO:altura agora|corte agora|altura da janela|pontos da tela por ponto da janela|
        // aberto por inteiro ou fechado por inteiro (1) ou no meio do caminho (0)
        if (partida.item)
            linhas.push("0\t0\tTESTE_ABISMO:" + [partida.item.vao, partida.item.corteAgora, janela.height,
                                                 partida.item.densidade, partida.item.movendo ? 0 : 1].join("|"))
        linhas.push("0\t0\tTESTE_SETAS_VISIVEIS:" + janela.setasVisiveis())
        linhas.push("0\t0\tTESTE_MOVIMENTO_REDUZIDO:" + (Tema.movimentoReduzido ? 1 : 0))
        linhas.push("0\t0\tTESTE_MODO_MOVIMENTO:" + Tema.modoMovimento)
        linhas.push("0\t0\tTESTE_MARGEM:" + Tema.margem)
        linhas.push("0\t0\tTESTE_GUIA:" + guia.frase)
        linhas.push("0\t0\tTESTE_GUIA_PERSISTENTE:" + (guia.temAviso && guia.persistente ? 1 : 0))
        linhas.push("0\t0\tTESTE_F11_SUSPENSAS:" + janela.pilhaSuspensaoF11.length)
        linhas.push("0\t0\tTESTE_MOVIMENTO_ATIVO:" + (janela.movimentoAtivo || guia.aguardandoChegada
                                                           || guia.chegadaDiretaPendente ? 1 : 0))
        linhas.push("0\t0\tTESTE_DESTAQUE_ATIVO:" + (guia.destacando ? 1 : 0))
        // Decisão 5 (R11, 25/11/2026): o item com o foco do teclado (o nome dele), para os testes do Tab.
        linhas.push("0\t0\tTESTE_FOCO:" + (janela.activeFocusItem && janela.activeFocusItem.objectName
                                               ? janela.activeFocusItem.objectName : ""))
        linhas.push("0\t0\tTESTE_FOCO_ADIADO:" + janela.focosAdiados)
        linhas.push("0\t0\tTESTE_FOCO_ADIADO_QUEM:" + janela.ultimoFocoAdiado)
        // B4 da revisão R6: na linha de lista com foco, o número dela e se é a destacada (setas e Enter).
        const comFoco = janela.activeFocusItem
        linhas.push("0\t0\tTESTE_FOCO_LINHA:" + (comFoco && comFoco.indice !== undefined && comFoco.atual !== undefined
                                                     ? comFoco.indice + (comFoco.atual ? ":atual" : ":outra") : ""))
        // T024c (AK-1, AL-6): o código de recuperação foi cortado? E o tamanho efetivo da letra e as linhas. Vazio com
        // a janelinha fechada.
        linhas.push("0\t0\tTESTE_CODIGO_CORTADO:" + (codigoDeRecuperacao.opened
                                                         ? (codigoMostrado.truncated ? 1 : 0) + "|"
                                                           + codigoMostrado.fontInfo.pixelSize + "|"
                                                           + codigoMostrado.lineCount
                                                         : ""))
        // T022 (T-26; M-67): quanto do código e da matriz a janela ainda guarda (só os tamanhos, nunca o conteúdo),
        // também com a janelinha fechada. TESTE_CODIGO_GUARDADO:<caracteres do código>|<linhas da matriz>
        linhas.push("0\t0\tTESTE_CODIGO_GUARDADO:" + codigoDeRecuperacao.codigo.length + "|"
                    + (codigoDeRecuperacao.matriz ? codigoDeRecuperacao.matriz.length : 0))
        // T024 (T-21, M-69k): quantas vezes o cartão foi desenhado para gravar (-1 no programa da loja) e se o Print
        // ainda guarda os dados do cartão (1) ou não (0); revisão 36, R1: e se o diálogo de salvar está aberto (1/0).
        linhas.push("0\t0\tTESTE_PRINT:" + Sistema.desenhos_do_print() + "|" + (printDoCodigo.dados !== "" ? 1 : 0)
                    + "|" + (printDoCodigo.dialogoAberto ? 1 : 0))
        console.info("TEXTOS-DA-TELA-INICIO\n" + linhas.join("\n") + "\nTEXTOS-DA-TELA-FIM")
    }
    // A15 (--medir-toque): onde o dedo aciona cada controle. Botões, caixas
    // de marcar e listas (AbstractButton, ComboBox), campos de texto,
    // MouseArea e TapHandler (com a margem dele). Uma linha por controle:
    // TOQUE:tipo|componente|classe|nome|x,y,largura,altura|ativo, em pixels
    // lógicos da janela (no celular, dp). E RET: o retângulo de cada texto
    // (x,y,largura,altura,largura e altura do desenho,largura natural), para
    // conferir que nada fica por cima dele nem o espreme.
    function medir(item, linhas) {
        function classe(o) {
            return String(o).split("(")[0].replace(/(_QMLTYPE_\d+|_QML_\d+)+$/, "")
        }
        // O dono do texto. A SuperficieCartao é só o fundo do cartão (era um Rectangle): o dono é quem a usa.
        function componente(o) {
            for (let p = o; p; p = p.parent) {
                const c = classe(p)
                if (!c.startsWith("QQuick") && !c.startsWith("QObject") && c !== "SuperficieCartao")
                    return c
            }
            return classe(o)
        }
        function nome(o, fundo) {
            let t = typeof o.text === "string" ? o.text : ""
            // T098 (Astra #6): num campo de senha o text é a senha em claro; o despejo usa o que a tela mostra.
            if (o.echoMode !== undefined && o.echoMode !== TextInput.Normal)
                t = typeof o.displayText === "string" ? o.displayText : ""
            if (t.trim() === "" && typeof o.nomeAcessivel === "string")
                t = o.nomeAcessivel
            if (t.trim() === "" && typeof o.displayText === "string")
                t = o.displayText
            if (t.trim() === "" && fundo > 0)
                for (let i = 0; i < o.children.length && t.trim() === ""; i++)
                    if (o.children[i].visible)
                        t = nome(o.children[i], fundo - 1)
            if (janela.emSegredo(o))
                t = janela.mascarar(t)
            return t.replace(/[\s|]+/g, " ").trim()
        }
        function linha(tipo, o, dono, margem) {
            if (o.width <= 0 || o.height <= 0)
                return
            const q = o.mapToItem(null, -margem, -margem)
            const w = o.width + 2 * margem, h = o.height + 2 * margem
            linhas.push(Math.round(q.x + w / 2) + "\t" + Math.round(janela.yVisto(q.y + h / 2)) + "\tTOQUE:" + tipo + "|"
                        + componente(dono) + "|" + classe(dono) + "|" + (nome(dono, 4) || "-") + "|"
                        + [q.x, janela.yVisto(q.y), w, janela.alturaVista(q.y, h)].map(v => Math.round(v * 10) / 10).join(",")
                        + "|" + (o.enabled ? 1 : 0))
        }
        let tipo = ""
        if (item.autoRepeat !== undefined && item.checkable !== undefined)
            tipo = "botao"
        else if (item.currentIndex !== undefined && item.popup !== undefined && item.displayText !== undefined)
            tipo = "lista"
        else if (item.pressAndHoldInterval !== undefined && item.acceptedButtons !== undefined)
            tipo = item.enabled ? "mousearea" : ""
        else if (item.cursorPosition !== undefined && item.readOnly === false)
            tipo = "campo"
        if (tipo !== "")
            linha(tipo, item, tipo === "mousearea" && item.parent ? item.parent : item, 0)
        const rs = item.resources
        for (let k = 0; rs && k < rs.length; k++) {
            const h = rs[k]
            if (h && h.gesturePolicy !== undefined && h.tapCount !== undefined && h.enabled)
                linha("tap", item, item, h.margin || 0)
        }
        if (item.contentWidth !== undefined && item.horizontalAlignment !== undefined && item.font !== undefined
                && item.cursorPosition === undefined && typeof item.text === "string" && item.text.trim() !== "") {
            const q = item.mapToItem(null, 0, 0)
            // Depois da largura natural, a parte que os pais com recorte (clip) deixam à vista: x,y,largura,altura.
            // Um texto embaixo da rolagem não está à vista; a conferência de contraste não o mede (BUG-20261208-L5RC).
            let v0x = -1e6, v0y = -1e6, v1x = 1e6, v1y = 1e6
            for (let p = item.parent; p; p = p.parent) {
                if (!p.clip)
                    continue
                const c = p.mapToItem(null, 0, 0)
                v0x = Math.max(v0x, c.x); v0y = Math.max(v0y, c.y)
                v1x = Math.min(v1x, c.x + p.width); v1y = Math.min(v1y, c.y + p.height)
            }
            linhas.push(Math.round(q.x + item.width / 2) + "\t" + Math.round(janela.yVisto(q.y + item.height / 2)) + "\tRET:"
                        + [q.x, janela.yVisto(q.y), item.width, janela.alturaVista(q.y, item.height), item.contentWidth,
                           item.contentHeight, item.implicitWidth, v0x, janela.yVisto(v0y), Math.max(0, v1x - v0x),
                           janela.alturaVista(v0y, Math.max(0, v1y - v0y))].map(v => Math.round(v * 10) / 10).join(",")
                        + "|" + item.horizontalAlignment + "|" + componente(item) + "|"
                        + (janela.emSegredo(item) ? janela.mascarar(item.text) : item.text).replace(/[\s|]+/g, " ").trim())
        }
    }

    Movimento { id: movimento }

    // 016 T050 (só nos testes, com --textos-da-tela): --avisos-de-teste=<JSON em base64> traz grupos de avisos com o
    // texto escolhido, [[[texto, tipo], ...], ...]; cada Ctrl+Shift+F10 solta o grupo seguinte. Tipos especiais:
    // "olho" põe o Tema.oculto ("1" fecha, "0" abre), "tema" e "movimento" trocam o Tema.tema e o Tema.modoMovimento,
    // e "forma_errada" faz uma chamada com a senha do gerente na forma errada (R4.9, T-50). Sem a opção, nada.
    property var avisosDeTeste: {
        if (!textosDaTela)
            return []
        const a = Qt.application.arguments.find(x => x.startsWith("--avisos-de-teste="))
        return a ? JSON.parse(Qt.atob(a.slice("--avisos-de-teste=".length))) : []
    }
    property int proximoAvisoDeTeste: 0
    Shortcut {
        sequence: "Ctrl+Shift+F10"
        enabled: janela.textosDaTela && janela.avisosDeTeste.length > 0
        context: Qt.ApplicationShortcut
        onActivated: {
            const grupo = janela.avisosDeTeste[janela.proximoAvisoDeTeste] || []
            janela.proximoAvisoDeTeste++
            for (const [texto, tipo] of grupo) {
                if (tipo === "olho") {
                    if (Tema.oculto !== (texto === "1"))
                        Tema.trocarOlho()
                }
                else if (tipo === "tema")
                    Tema.tema = texto
                else if (tipo === "movimento")
                    Tema.modoMovimento = texto
                else if (tipo === "forma_errada")
                    janela.chamarGerente(texto, function () {})
                else
                    janela.avisar(texto, tipo)
            }
            console.log("TESTE_AVISOS_SOLTOS:" + janela.proximoAvisoDeTeste)
        }
    }

    // O abismo de notificações (0.9.20, 023): os avisos rápidos aparecem em pílulas dentro de um vão preto que parte a
    // tela perto do pé (FilaDoAbismo: as regras; Abismo e PilulaDoAviso: o desenho; TelaPartida: o vão).
    //
    // A RESERVA: com `abismoLigado` falso, volta o cartão do alto (Aviso.qml), igual ao de antes, e nada disto é criado.
    // Ele também assume sozinho quando o abismo não tem como abrir: no celular, na janela baixa demais ou se a
    // TelaPartida não carregar. Nos testes, --textos-da-tela --sem-abismo.
    property bool abismoLigado: !textosDaTela || !Qt.application.arguments.includes("--sem-abismo")
    readonly property bool abismoDisponivel: abismoLigado && !Tema.celular && abismoDeTeste === null
                                            && partida.status === Loader.Ready
    readonly property bool abismoServe: abismoDisponivel && height >= 428
    property alias avisosDoAbismo: filaDoAbismo
    readonly property Item telaPartida: partida.item
    FilaDoAbismo {
        id: filaDoAbismo
        pessoa: janela.estado.usuario ? janela.estado.usuario.id || "" : ""
        telaAtual: pilha.currentItem
        lugar: pilha.currentItem ? pilha.currentItem.nomeNaNavegacao || "" : ""
        // No Início, o que só informa passa em 5 s; nas outras telas, em 10 s (dono, 21 e 25/12/2026).
        // Com o pedido de fechar esperando o recado passar, 5 s também: quem mandou fechar não fica esperando mais que antes.
        prazo: janela.fecharQuandoOAvisoPassar || (pilha.currentItem && pilha.currentItem.objectName === "telaInicio") ? 5000 : 10000
        onPessoaChanged: Qt.callLater(limparDeOutraPessoa)
        onTelaAtualChanged: Qt.callLater(() => conferirAutores(t => !!t && pilha.find(i => janela._pertenceATela(t, i)) !== null))
        onTotalChanged: {
            Qt.callLater(janela.passarAoCartao)
        }
        darLugar: () => janela.janelinhasDaoLugar()
        onPediuDestino: destino => {
            const propriedades = {}
            for (const nome of Object.keys(destino))
                if (nome !== "funcao")
                    propriedades[nome] = destino[nome]
            janela.abrir(destino.funcao, propriedades)
        }
        onFalhouAoAgir: janela.avisar("Não deu para continuar daqui. Abra a tela de novo.", "erro")
    }
    // O abismo deixou de servir com avisos esperando: eles saem pelo cartão, um de cada vez, e nenhum se perde.
    onAbismoServeChanged: {
        Qt.callLater(passarAoCartao)
        Qt.callLater(_seguirDepoisDoVao)
    }
    Connections {
        target: aviso
        function onAtivoChanged() { Qt.callLater(janela.passarAoCartao) }
    }
    function passarAoCartao() {
        const chave = filaDoAbismo.vivas()[0]
        if (abismoServe || aviso.ativo || chave === undefined)
            return
        const a = filaDoAbismo.dizer(chave)
        aviso.mostrar(a.texto, a.tipo)
        filaDoAbismo.sair(chave, "cartao")
    }

    // Onde a tela se parte: sempre no mesmo lugar em cada tamanho de janela, perto do pé, com lugar para três avisos e
    // ainda 72 de tela embaixo (dono, 22/12/2026).
    readonly property real corteNormal: Math.max(0, Math.min(height * 0.755, height - 308))
    // Dois casos o mudam: ele não passa pelo meio da luz da guia nem, sem ela, do campo em que a pessoa está digitando (o vão
    // abre logo abaixo); e, na janela pequena, sobe para a tela ainda continuar embaixo de um vão alto.
    property real corteDosAvisos: corteNormal
    // Para a tela se arrumar em volta dele. No pé da janela, o vão não a parte.
    readonly property real corteParaATela: partida.item && partida.item.noPe ? 0 : corteDosAvisos
    onCorteNormalChanged: acertarCorteDosAvisos()
    onActiveFocusItemChanged: {
        if (_pertenceATela(activeFocusItem, pilha))
            focoDaTela = activeFocusItem
        Qt.callLater(acertarCorteDosAvisos)
    }
    function acertarCorteDosAvisos() {
        // A tela ainda rola até o campo: a luz só tem lugar quando ele chegar.
        if (guia.aguardandoChegada)
            return
        const onde = Math.max(0, Math.min(corteNormal, height - 24 - (partida.item ? partida.item.altura : 0)))
        let certo = onde
        const entrada = activeFocusItem
        if (guia.alvo) {
            certo = abaixoDasLuzes(onde)
        } else if (entrada && entrada.cursorRectangle !== undefined && _pertenceATela(entrada, pilha)) {
            let campo = entrada
            for (let i = entrada.parent; i && i !== pilha; i = i.parent)
                if (i.entrada === entrada)
                    campo = i
            const de = campo.mapToItem(null, 0, 0).y, ate = de + campo.height
            if (de < certo && ate > certo && campo.height < 200)
                certo = ate + 8 + 96 + 40 <= height ? ate + 8 : Math.max(0, de - 8)
        }
        corteDosAvisos = certo
    }
    // O brilho inteiro de cada luz fica do mesmo lado do vão. Conta só o que a rolagem deixa à vista.
    function abaixoDasLuzes(onde) {
        const area = guia.recorte, brilho = Tema.buscaAlcance
        let corte = onde
        for (const l of Array.from(guia.luzes).sort((a, b) => a.y - b.y)) {
            const de = Math.max(area.y, l.y - brilho), ate = Math.min(area.y + area.height, l.y + l.height + brilho)
            if (de < corte && ate > corte)
                corte = ate
        }
        return corte
    }
    // Rolando com a mão, o vão espera a lista parar para sair da frente.
    Timer {
        id: corteDepoisDaLuz
        interval: 150
        onTriggered: janela.acertarCorteDosAvisos()
    }
    Connections {
        target: guia
        function onLuzesChanged() { corteDepoisDaLuz.restart() }
        function onChegouAoCampo() { janela.acertarCorteDosAvisos() }
        // A frase de fim que passa sozinha acabou.
        function onTemAvisoChanged() {
            if (!guia.temAviso)
                janela.fimDaGuia = null
        }
    }

    // ---- O vão parado: a tela só muda, rola e acende depois dele ----
    readonly property bool vaoAndando: !!partida.item && partida.item.movendo
    readonly property bool vaoParado: !partida.item || (partida.item.assentado && !temJanelinhaAberta && janelinhasFechando.length === 0)
    property var _depoisDoVao: null
    // Roda `f` já, e devolve true, ou quando o vão parar. Uma só de cada vez: a última vale, e ela confere se ainda é a hora.
    function quandoOVaoParar(f) {
        _depoisDoVao = null
        if (!abismoServe || vaoParado) {
            f()
            return true
        }
        _depoisDoVao = f
        esperaDoVao.faltam = 20
        esperaDoVao.restart()
        return false
    }
    onVaoParadoChanged: if (vaoParado) Qt.callLater(_seguirDepoisDoVao)
    function _seguirDepoisDoVao() {
        const f = _depoisDoVao
        if (!f || (abismoServe && !vaoParado && esperaDoVao.faltam > 0))
            return
        _depoisDoVao = null
        esperaDoVao.stop()
        f()
    }
    // Se ele não parar nunca, 2 s bastam. Com o dedo na tela, uma janelinha ou uma espera na frente, ele não tem como parar.
    Timer {
        id: esperaDoVao
        property int faltam: 0
        interval: 100
        repeat: true
        onTriggered: {
            if (partida.item && (partida.item.gesto || partida.item.esperar || janela.temJanelinhaAberta))
                return
            --faltam
            janela._seguirDepoisDoVao()
        }
    }

    // ---- As janelinhas dentro do vão (dono, 30/12/2026) ----
    // Toda janelinha (Painel) abre no vão, logo abaixo do que a pessoa tocou. A de cima de todas diz a altura dele; as outras
    // esperam, sem aparecer, e voltam como estavam. As pílulas ficam embaixo dela, no mesmo vão.
    // A senha do olho tem miolo rolável e cabe no vão mesmo quando os avisos usam o cartão do alto.
    readonly property Item folhaDoVao: abismoDisponivel && (abismoServe || pedirGerente.senhaDoOlho)
                                        && partida.item ? partida.item.folha : null
    readonly property var janelinhaDoVao: folhaDoVao && temJanelinhaAberta ? janelinhasAbertas[janelinhasAbertas.length - 1] : null
    // Onde a tela se parte, até onde vai o cabeçalho e a altura da linha tocada (veja TelaPartida).
    property var lugarDoVao: ({ corte: corteNormal, dobra: 0, alto: 0 })
    readonly property real alturaDasPilulas: partida.item ? partida.item.altura : 0
    // O que sobra para a janelinha: em cima ficam à vista o título da tela e a linha tocada; embaixo, as pílulas. Na janela
    // pequena, o cabeçalho sobe com o resto e fica só a linha: senão, da janelinha só caberiam os botões.
    readonly property real alturaNoVao: {
        const livre = height - alturaDasPilulas, sobra = livre - Math.max(72, lugarDoVao.dobra + lugarDoVao.alto)
        return sobra >= 320 ? sobra : livre - Math.max(72, lugarDoVao.alto)
    }

    // O último gesto na tela: o que a pessoa apertou. Uma tecla o apaga, e vale o campo ou botão que está com o cursor.
    property var ultimoToque: null
    property Item focoDaTela: null
    function anotarToque(x, y) {
        // Dentro de uma janelinha, a tela não foi tocada. Num menu ou numa lista por cima dela, vale o toque que os abriu.
        if (temJanelinhaAberta)
            return
        // A EntradaPartida entrega o toque por dentro: as pílulas ficam depois da última linha da tela.
        if (partida.item.aberto && y >= height - partida.item.vao) {
            ultimoToque = { noAviso: true, tela: pilha.currentItem, quando: Date.now() }
            return
        }
        const camada = partida.item.camada, porCima = camada ? camada.childAt(x, y) : null
        if (porCima && String(porCima).startsWith("QQuickPopupItem") && ultimoToque)
            ultimoToque.quando = Date.now()
        else
            ultimoToque = { item: itemNoPonto(x, y), y: y, tela: pilha.currentItem, quando: Date.now() }
    }
    function acharLugarDoVao() {
        // Uma por cima da outra, ou logo depois da outra: no mesmo vão.
        if (!folhaDoVao || temJanelinhaAberta || partida.item.comFolha)
            return
        const tela = pilha.currentItem
        const topo = cabecalhoDe(tela)
        const de = topo ? topo.mapToItem(null, 0, 0).y : 0, ate = topo ? Math.ceil(de + topo.height) + 4 : 0
        const dobra = de >= 0 && ate < height * 0.45 ? ate : 0
        const t = ultimoToque && ultimoToque.tela === tela && Date.now() - ultimoToque.quando < 3000 ? ultimoToque : null
        if (t && t.noAviso) {
            lugarDoVao = { corte: dobra || corteDosAvisos, dobra: dobra, alto: 0 }
            return
        }
        const linha = linhaEmVolta(t ? t.item : focoDaTela, tela, t ? t.y : -1)
        const fim = height - (partida.item ? partida.item.calco.implicitHeight : 0)
        if (!linha) {
            lugarDoVao = { corte: corteDosAvisos, dobra: dobra, alto: 0 }
        } else if (linha.ate <= dobra) {
            lugarDoVao = { corte: dobra, dobra: dobra, alto: 0 }
        } else {
            const corte = Math.min(Math.ceil(linha.ate) + 8, fim)
            lugarDoVao = { corte: corte, dobra: dobra, alto: corte - Math.floor(Math.max(dobra, linha.de)) + 8 }
        }
    }
    // O topo da tela (TopoComSeta), à vista: o mais perto da raiz dela.
    function cabecalhoDe(tela) {
        const fila = tela ? [tela] : []
        for (let n = 0; n < fila.length && n < 400; ++n) {
            const i = fila[n]
            if (i.tamanhoTitulo !== undefined && i.descidaSeta !== undefined)
                return i
            for (const f of i.children)
                if (f.visible && f.height > 0)
                    fila.push(f)
        }
        return null
    }
    // De onde a onde vai, na janela, o que a pessoa tocou, inteiro: o botão, o Campo com o título e o erro, a linha da lista
    // e a faixa em que estão lado a lado. `y`: o lugar do toque, quando não foi em nada disso.
    function linhaEmVolta(item, tela, y) {
        const alta = 200
        let achada = null, rolagem = null
        for (let i = item; i && i !== tela; i = i.parent) {
            if (i.flickableDirection !== undefined) {
                rolagem = i
                break
            }
            if (i.height <= alta && (typeof i.rotulo === "string" || (i.down !== undefined && i.clicked !== undefined)
                                     || (i.modelData && typeof i.modelData === "object")))
                achada = i
        }
        while (achada && achada.parent !== tela && achada.parent !== rolagem?.contentItem
               && achada.parent.height <= Math.min(alta, achada.height + 48))
            achada = achada.parent
        if (!achada)
            return y < 0 ? null : { de: y - 24, ate: y + 24 }
        const de = achada.mapToItem(null, 0, 0).y
        // Do que a lista esconde, embaixo, a linha não precisa.
        const pe = rolagem ? rolagem.mapToItem(null, 0, rolagem.height).y : height
        return { de: de, ate: Math.min(de + achada.height, pe) }
    }

    // A seta do vão (dono, 30/12/2026): só com o que é fixo, e nenhum aviso sai por causa dela (ele se fecha com o clique). Com uma
    // janelinha no vão, a seta é a dela (Painel). Vale o primeiro caso:
    // - a guia: desiste e volta para onde a pessoa estava. Na tela de destino, quem sai é a tela, que pergunta antes de perder o
    //   que foi digitado;
    // - a frase de fim da guia, ou a da ficha que não salvou: some junto com a luz, e a pessoa fica onde está;
    // - o modo seguro: a tela de antes. O vão fica.
    // A frase que só diz que deu certo, sem botão a apontar, passa sozinha: é temporária como um aviso.
    readonly property bool temFixo: modoSeguroNoAbismo || guia.frase !== "" && !!(guiaAtiva || validacaoAtiva || fimDaGuia?.botao)
    readonly property bool soOModoSeguro: modoSeguroNoAbismo && filaDoAbismo.total === 0 && (guiaDoSeguro || guia.saindo || guia.frase === "")
    function setaDoVao() {
        const g = guiaAtiva
        if (g && g.comecou && (g.mesmaTela || pilha.currentItem !== g.origem))
            retornar(true)
        else if (g)
            concluirGuia(false)
        else if (fimDaGuia)
            acabarFimDaGuia()
        else if (validacaoAtiva)
            encerrarValidacaoProgressiva()
        else if (modoSeguroNoAbismo && pilha.depth > 1)
            retornar(true)
    }

    // A tela partida sem aviso nenhum, para medir: --textos-da-tela e --abismo-de-teste=<altura>[,<onde parte, de 0 a 1>];
    // Ctrl+Shift+F9 abre e fecha. Com ela, os avisos saem pelo cartão.
    readonly property var abismoDeTeste: {
        if (!textosDaTela)
            return null
        const a = Qt.application.arguments.find(x => x.startsWith("--abismo-de-teste="))
        if (!a)
            return null
        const [altura, fracao] = a.slice(a.indexOf("=") + 1).split(",").map(Number)
        return { altura: altura || 96, fracao: fracao || 0.755 }
    }
    property bool abismoDeTesteAberto: false
    property bool abismoVariacao: false
    property bool preparandoVariacao: false
    function orientarVariacao(ativa) {
        if (abismoDeTeste !== null) return
        if (ativa) preparandoVariacao = true
        abismoVariacao = ativa
        if (!ativa && (!partida.item || !partida.item.aberto)) preparandoVariacao = false
    }
    footer: partida.item ? partida.item.calco : null
    Loader {
        id: partida
        active: (janela.abismoLigado && !Tema.celular) || janela.abismoDeTeste !== null || janela.preparandoVariacao
        sourceComponent: telaDoAbismo
    }
    LimpezaNaPausa {
        programa: janela
        abismoAndando: partida.item?.movendo ?? false
    }
    Component {
        id: telaDoAbismo
        TelaPartida {
            id: partidaDoAbismo
            programa: janela
            // O último pai: no Qt 6.12 há um nível a mais que no 6.8.
            raiz: {
                let r = janela.contentItem
                while (r.parent)
                    r = r.parent
                return r
            }
            fundo: janela.background
            superficie: janela.contentItem
            larguraDaJanela: janela.width
            alturaDaJanela: janela.height
            corte: janela.abismoDeTeste ? Math.min(janela.height * janela.abismoDeTeste.fracao,
                            janela.height - janela.abismoDeTeste.altura - 72)
                                       : janela.janelinhaDoVao ? janela.lugarDoVao.corte
                                       // Uma tira de tela com menos de 24 embaixo não mostra nada: o vão encosta no pé.
                                       : janela.height - janela.corteDosAvisos - altura < 24 ? janela.height : janela.corteDosAvisos
            alturaDaFolha: janela.janelinhaDoVao ? janela.janelinhaDoVao.alturaNoVao || 0 : 0
            dobra: janela.lugarDoVao.dobra
            alto: janela.lugarDoVao.alto
            // No pé da janela: a orientação da variação e o modo seguro, quando está sozinho.
            noPe: janela.abismoDeTeste === null && !janela.janelinhaDoVao && (janela.abismoVariacao || janela.soOModoSeguro)
            comBorda: janela.abismoLigado && janela.abismoDeTeste === null
            coberta: fechando.visible
            // A espera curta pode reabrir a mesma janelinha. Quando a espera aparece inteira, a folha vazia já pode
            // sair. Os avisos novos esperam, mas a pergunta de fechar precisa abrir mesmo durante a operação.
            esperar: fechando.visible || janela.janelinhasFechando.length > 0
                     || (espera.visible && !janela.janelinhaDoVao && (!comFolha || espera.opacity < 1))
            readonly property real daVariacao: janela.abismoVariacao ? Math.max(62, instrucaoVariacao.implicitHeight + 20) : 0
            altura: janela.abismoDeTeste ? (janela.abismoDeTesteAberto ? janela.abismoDeTeste.altura : 0)
                    : daVariacao + (avisos.item ? avisos.item.alturaPedida : 0)
            onAlturaChanged: Qt.callLater(janela.acertarCorteDosAvisos)
            onMovendoChanged: if (!movendo) Qt.callLater(janela.acertarCorteDosAvisos)
            onAbertoChanged: if (!aberto && !janela.abismoVariacao && !janela.abismoDeTeste)
                // (Com o programa fechando, `janela` já não existe quando a vez chega.)
                Qt.callLater(() => { if (janela && !janela.abismoVariacao) janela.preparandoVariacao = false })
            onRodaNoAbismo: (angulo, pontos) => { if (avisos.item) avisos.item.rolar(angulo, pontos) }
            onApertou: (x, y) => janela.anotarToque(x, y)
            onTeclou: if (!janela.temJanelinhaAberta) janela.ultimoToque = null
            onVoltar: janela.setaDoVao()
            function escapar() { avisos.item.escapar() }
            function pilulas() { return avisos.item ? avisos.item.pilulasVivas() : [] }
            function presas() { return avisos.item ? avisos.item.presas() : [] }
            Loader {
                id: avisos
                active: janela.abismoLigado && janela.abismoDeTeste === null
                y: partidaDoAbismo.daVariacao
                width: parent.width
                height: Math.max(0, parent.height - y)
                sourceComponent: Abismo {
                    id: doAbismo
                    fila: filaDoAbismo
                    comJanelinha: !!janela.janelinhaDoVao
                    onDevolverFoco: {
                        const f = janela.focoDaTela
                        if (f && f.visible && f.enabled && janela._pertenceATela(f, pilha.currentItem))
                            f.forceActiveFocus()
                        else
                            pilha.forceActiveFocus()
                    }
                    comSeta: janela.temFixo && !janela.janelinhaDoVao
                    setaVale: guia.frase !== "" || pilha.depth > 1
                    onTocado: if (guia.frase !== "" && !janela.temFixo) janela.fimDaGuia ? janela.acabarFimDaGuia() : guia.encerrar()
                    onVoltar: partidaDoAbismo.voltar()
                    situacao: janela.modoSeguroNoAbismo ? janela.fraseDoModoSeguro : ""
                    // Na tela de entrada não há o que abrir: o botão espera alguém entrar. Na menor janela, com outra pílula
                    // junto, ele espera ela sair: sem isso, sobraria pouca tela em cima do vão.
                    botaoDaSituacao: janela.soOModoSeguro || !Tema.estreito || janela.height >= 560 ? janela.botaoDoSeguro : ""
                    onAcionouSituacao: if (janela.janelinhasDaoLugar()) janela.guiarModoSeguro()
                    fraseDaGuia: janela.guiaDoSeguro || janela.modoSeguroNoAbismo && guia.saindo ? "" : guia.frase
                    tipoDaGuia: guia.estado === "erro" ? "erro" : guia.estado === "satisfeito" ? "ok" : "acao"
                    opacidadeDaGuia: guia.opacidadeDaFrase
                    // Três de uma linha pedem 236, e três de duas, 278: cabem as três, e a tela ainda continua embaixo do vão,
                    // onde quer que ele se abra, descontadas as presas. No pé, ele não passa de 236. Embaixo de uma janelinha, ou
                    // com a frase da guia, cabe um aviso de cada vez: a altura é delas. E um sempre cabe. Na janela baixa ficam dois à
                    // vista, e os outros rolam: com três, não sobraria tela para o total e os botões.
                    alturaMaxima: Math.max(96 + doAbismo.faixaDaSeta, Math.min(janela.height - 192 - doAbismo.alturaDasPresas, janela.height < 600 ? 180 : janela.height,
                        janela.janelinhaDoVao || guia.frase !== "" ? 120 + doAbismo.faixaDaSeta : partidaDoAbismo.noPe ? 236
                        : janela.height - Math.max(janela.corteNormal, janela.corteDosAvisos) - 24 - doAbismo.alturaDasPresas) - partidaDoAbismo.daVariacao)
                    parado: partidaDoAbismo.aberto && !partidaDoAbismo.movendo && !partidaDoAbismo.gesto
                    travado: espera.visible || fechando.visible
                    pausado: espera.visible || janela.visibility === Window.Minimized || janela.visibility === Window.Hidden
                }
            }
            Text {
                id: instrucaoVariacao
                visible: janela.abismoVariacao
                anchors.horizontalCenter: parent.horizontalCenter
                y: Math.round((partidaDoAbismo.daVariacao - implicitHeight) / 2)
                width: Math.min(840, janela.width - 40)
                color: "white"
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                font.pixelSize: 16
                text: "Confira a comissão. Em branco, vale a taxa do vendedor. Com 0%, este item não paga comissão."
            }
        }
    }
    Shortcut {
        sequence: "Ctrl+Shift+F9"
        enabled: janela.abismoDeTeste !== null
        context: Qt.ApplicationShortcut
        onActivated: janela.abismoDeTesteAberto = !janela.abismoDeTesteAberto
    }

    // A reserva do abismo: o aviso rápido no alto, abaixo da faixa do modo seguro e da orientação da guia.
    Aviso {
        id: aviso
        topo: faixaModoSeguro.height + guia.alturaNoAlto
        telaAtual: pilha.currentItem
        janelinhas: janela.janelinhasAbertas.length
    }

    Guia {
        id: guia
        topo: faixaModoSeguro.height
        noVao: janela.abismoServe
        quandoOVaoParar: f => janela.quandoOVaoParar(f)
    }

    Dialogo {
        id: dialogo
        // A pergunta de fechar deu lugar a outra antes da resposta: o pedido de fechar vale quando a outra fechar.
        onPerguntaTrocada: (anterior) => {
            if (anterior !== null && anterior === janela.perguntaDeFechar)
                janela.fecharDepoisDaPergunta = true
        }
        onClosed: {
            if (!janela.fecharDepoisDaPergunta || dialogo.visible)
                return
            janela.fecharDepoisDaPergunta = false
            Qt.callLater(() => janela.close())
        }
    }

    // Espera de uma função demorada (0.9.15): cobre a janela na hora (nada
    // recebe clique, nem o segundo de um duplo clique) e mostra o que está
    // sendo feito com a barra andando. A operação roda à parte: a janela não
    // trava.
    Connections {
        target: Api
        function onEsperaComecou(texto) {
            // Enquanto o serviço está ocupado, uma revogação pode estar a caminho.
            Tema.gruposLiberados = []
            espera.texto = texto
            espera.visible = true
        }
        function onEsperaTerminou() {
            espera.visible = false
            if (!Tema.oculto)
                janela.conferirOlho(false)
        }
    }
    Item {
        id: espera
        // Durante o aperto, a espera fica dentro do painel modal (senão o Voltar e o Esc não chegam), mas no item do
        // próprio painel, e não no contentItem, que é um ColumnLayout (parecer 71, M-1).
        parent: Api.painelDoAperto && Api.painelDoAperto.contentItem && Api.painelDoAperto.contentItem.parent
                ? Api.painelDoAperto.contentItem.parent : janela.contentItem
        property string texto: ""
        property string detalhe: ""
        visible: false
        anchors.fill: parent
        z: 1800
        // Aparece aos poucos: uma operação rápida nem chega a piscar.
        enabled: !dialogo.visible
        opacity: visible && enabled ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Tema.duracaoEsmaecer(220); easing.type: Easing.InQuad } }
        // Segura o teclado enquanto espera e, no fim, devolve o foco a quem
        // tinha (uma janelinha aberta continua respondendo ao Esc).
        property Item focoAntes: null
        onVisibleChanged: {
            if (visible) {
                focoAntes = janela.activeFocusItem
                forceActiveFocus()
            } else if (focoAntes) {
                const anterior = focoAntes
                focoAntes = null
                // Enquanto a operação rodava a pessoa pode ter aberto a pergunta de saída.
                // Devolver o foco ao campo de trás deixa o Esc fora da pergunta.
                if (dialogo.opened && dialogo._eDeCima)
                    dialogo.escolherFoco()
                else if (anterior.visible)
                    anterior.forceActiveFocus()
            }
        }
        focus: visible
        Keys.onPressed: evento => {
            if ((evento.key === Qt.Key_Escape || evento.key === Qt.Key_Back) && Api.painelDoAperto)
                Api.desistirDoAperto()
            evento.accepted = true
        }
    }
    // Só o desenho sobe para a raiz, acima das tiras e das bordas. O teclado continua na espera da janela
    // enquanto o vão se fecha, ou no próprio painel durante a conferência da senha.
    Rectangle {
        readonly property bool sobreOVao: !!partida.item && partida.item.aberto && !Api.painelDoAperto
        parent: sobreOVao ? partida.item.raiz : espera
        anchors.fill: parent
        z: sobreOVao ? 3000002 : 0
        visible: espera.visible
        enabled: espera.enabled
        opacity: sobreOVao ? espera.opacity : 1
        color: Tema.veu
        MouseArea { anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.AllButtons; onWheel: (r) => r.accepted = true }
        Timer {
            interval: 300
            repeat: true
            running: espera.visible
            onTriggered: espera.detalhe = Sistema.fazendo()
        }
        SuperficieCartao {
            anchors.centerIn: parent
            width: Math.min(460, parent.width - 40)
            height: colunaEspera.implicitHeight + 48
            radius: Tema.raio + 3
            ColumnLayout {
                id: colunaEspera
                x: 24
                y: 24
                width: parent.width - 48
                spacing: 12
                // Na conferência da senha, a mesma seta da janelinha (decisão definitiva do dono: só a seta, sem
                // texto); faz o mesmo que o Esc. No celular some, como no Painel: lá é o voltar do aparelho.
                // 016, item 5: o topo comum, com o título à direita da seta (sem a seta, o título à esquerda).
                TopoComSeta {
                    // No vão, a seta é a do canto dele, que continua à vista ao lado da espera.
                    comSeta: Api.painelDoAperto !== null && !Api.painelDoAperto.noVao
                    titulo: espera.texto
                    tamanhoTitulo: 26
                    tamanhoSeta: Tema.medida.setaJanelinha
                    descidaSeta: 0
                    Layout.fillWidth: true
                    onVoltar: Api.desistirDoAperto()
                }
                Nota {
                    // Parecer 73, N-2: na conferência da senha (segundos, com o Voltar) o aviso não cabe.
                    // T023 (parecer 116, B-1): sem prometer "minutos" numa espera de segundos (salvar, trocar a senha):
                    // a frase serve às duas.
                    visible: espera.detalhe !== "" || Api.painelDoAperto === null
                    text: janela.fecharAoAbrir ? (espera.detalhe !== "" ? espera.detalhe + "\n" : "")
                                                 + "Ele fecha sozinho assim que terminar de abrir. Nada se perde."
                          : espera.detalhe !== "" ? espera.detalhe : "Não feche o Rustinho até terminar."
                    font.pixelSize: 15
                    Layout.fillWidth: true
                }
                // Barra andando (o tempo que falta não é conhecido).
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 8
                    radius: 4
                    color: Tema.sombra(0.1)
                    clip: true
                    Rectangle {
                        id: faixaEspera
                        width: Tema.movimentoReduzido ? parent.width * 0.45 : parent.width * 0.32
                        x: Tema.movimentoReduzido ? (parent.width - width) / 2 : 0
                        height: parent.height
                        radius: 4
                        color: Tema.azulEscuro
                        NumberAnimation on x {
                            running: espera.visible && !Tema.movimentoReduzido
                            loops: Animation.Infinite
                            from: -faixaEspera.width
                            to: faixaEspera.parent.width
                            duration: 1300
                        }
                    }
                }
            }
        }
    }

    // Se o banco de dados não abrir, mostra o motivo.
    Rectangle {
        anchors.fill: parent
        visible: janela.erroGeral !== ""
        color: Tema.fundo
        z: 2000
        Column {
            anchors.centerIn: parent
            // No estreito, margens de 16: o botão "Começar uma loja nova neste computador" cabe inteiro em 340
            // (com 40 de cada lado, passava da tela; BUG-20261208-L5CO).
            width: Math.min(640, parent.width - (Tema.estreito ? 32 : 80))
            spacing: 16
            Titulo { text: "Não foi possível abrir o Rustinho"; width: parent.width; wrapMode: Text.WordWrap }
            Text {
                text: janela.erroGeral
                width: parent.width
                wrapMode: Text.WordWrap
                color: Tema.tinta
                font.family: Tema.serifa
                font.pixelSize: 16
            }
            // Parecer 81, B-1 (U3): a loja de antes da Beta (o `banco::TEXTO_ANTES_DA_BETA`, que a ponte manda sozinho)
            // nunca abre nesta versão: tentar de novo não adianta, e o texto já diz o que fazer.
            // 010 (T024b, AQ-1): tentar de novo abre de novo (a ponte esquece o erro guardado); com o banco já aberto e
            // o estado falhando, lê o estado como antes. Escondido onde tentar de novo não adianta.
            Botao {
                visible: !janela.lojaDeAntesDaBeta && !janela.versaoMaisNova && !janela.atualizacaoFalhou
                text: "Tentar de novo"
                onClicked: { if (Sistema.tentar_abrir_de_novo()) { janela.erroGeral = ""; janela.abrirBanco() } else if (janela.atualizarEstado()) janela.iniciar() }
            }
            // 010 (T024b, AQ-14): os dados são de uma versão mais nova; só resta fechar (nada é gravado).
            Botao {
                objectName: "fecharORustinho"
                visible: janela.versaoMaisNova
                text: "Fechar o Rustinho"
                onClicked: { janela.fecharSemBackup = true; Qt.quit() }
            }
            // 010 (T009b, M-30): a saída para a loja de antes da Beta. A ponte diz se é ela (não o texto da tela).
            Text {
                visible: janela.erroDaLojaNova !== ""
                text: janela.erroDaLojaNova
                textFormat: Text.PlainText
                width: parent.width
                wrapMode: Text.WordWrap
                color: Tema.tinta
                font.bold: true
                font.family: Tema.serifa
                font.pixelSize: 16
            }
            Botao {
                objectName: "comecarLojaNova"
                visible: janela.lojaDeAntesDaBeta
                text: "Começar uma loja nova neste computador"
                onClicked: janela.perguntarLojaNova()
            }
            // A atualização da estrutura falhou e o banco de antes voltou: só
            // tenta de novo quando alguém pede (0.9.15). 010 (T024b, N-1): a ponte diz se é ela (não o texto da tela).
            Botao {
                visible: janela.atualizacaoFalhou
                text: "Tentar a atualização de novo"
                tipo: "secundario"
                onClicked: {
                    if (Sistema.tentar_atualizacao_de_novo()) {
                        janela.erroGeral = ""
                        janela.abrirBanco()
                    }
                }
            }
        }
    }

    PerguntaMotivo {
        id: perguntaDescartarDesativado
        property var aoTerminar: null
        property var aoFechar: null
        onClosed: {
            const cb = aoFechar
            aoFechar = null
            if (cb)
                cb()
        }
        onFeito: {
            const cb = aoTerminar
            aoTerminar = null
            if (cb)
                cb()
        }
    }

    function iniciar() {
        // FALHA-01: no meio de uma entrada numa loja, volta para ela (para
        // continuar ou desistir); a loja nova só depois de desistir.
        if (estado.primeiraVez)
            trocarPara(estado.juntando ? "TelaJuntar" : "TelaBoasVindas")
        else
            trocarPara("TelaEntrar")
    }

    // Diagnóstico do Android (PEND-18): só existe no celular; no computador
    // "diagnostico" não existe e nada acontece.
    function marcarDiagnostico(texto) {
        if (typeof diagnostico !== "undefined")
            diagnostico.marcar(texto)
    }
    function _pertenceATela(item, tela) {
        if (!item || !tela)
            return false
        for (let p = item; p; p = p.parent)
            if (p === tela)
                return true
        return false
    }
    Connections {
        target: pilha
        function onCurrentItemChanged() {
            janela.encerrarApertosDaTela()
            // S2-R1: a conferência da lista é da tela que estava em cima; com
            // outra tela, ela termina (sem bloquear nada) e o toque guardado sai.
            if (conferirLinhaDoToque.running)
                janela.concluirConferenciaDoToque(false)
            janela.toqueNoBotao = null
            if (movimento.ativo && movimento.area && !janela._pertenceATela(movimento.area, pilha.currentItem))
                movimento.cancelar(true)
            // BUG-20261118-FXVT: a frase do fim da guia pertence à tela de origem; quando ela deixa de ser a tela atual
            // (voltar, substituir, Início), some.
            if (janela.fimDaGuia && pilha.currentItem !== janela.fimDaGuia.tela)
                janela.acabarFimDaGuia(true)
            // Destaque solto (notificação sem guia/validação) não vaza para outra tela,
            // mas não apaga um destaque que a tela recém-aberta já iniciou para si mesma. O que já se apaga com a frase
            // segue no passo dela.
            if (!janela.guiaAtiva && !janela.validacaoAtiva && !guia.saindo && (guia.destacando || guia.aguardandoChegada)
                    && (!guia.alvo || !janela._pertenceATela(guia.alvo, pilha.currentItem))) {
                guia.semDestaque(true)
            }
            // Validação progressiva (NCG-1) encerra quando a tela dela sai da pilha.
            if (janela.validacaoAtiva && (!janela.validacaoAtiva.tela
                    || pilha.find(item => item === janela.validacaoAtiva.tela) === null)) {
                janela.encerrarValidacaoProgressiva()
            }
            // NCG-3: limpa suspensões de telas já removidas da pilha e restaura ao retornar à origem.
            if (janela.pilhaSuspensaoF11.length > 0) {
                const vivas = janela.pilhaSuspensaoF11.filter(s => s.tela && pilha.find(item => item === s.tela) !== null)
                if (vivas.length !== janela.pilhaSuspensaoF11.length)
                    janela.pilhaSuspensaoF11 = vivas
                if (vivas.length > 0 && pilha.currentItem === vivas[vivas.length - 1].tela)
                    janela.restaurarBuscaLivreF11()
            }
            if (pilha.currentItem && typeof diagnostico !== "undefined") {
                diagnostico.telaPronta(String(pilha.currentItem).split("(")[0])
                contarSetasNoRegistro.restart()
            }
        }
    }
    // No Android também vai para o registro do sistema (logcat): o teste do
    // emulador (android/testar.sh) reprova quando o Rustinho não abre.
    onErroGeralChanged: {
        if (erroGeral === "")
            return
        marcarDiagnostico("erro ao abrir: " + erroGeral)
        if (typeof diagnostico !== "undefined")
            console.warn("Rustinho: erro ao abrir: " + erroGeral)
    }

    // D-07: usuário desativado (aqui ou em outro caixa) ou sessão perdida:
    // volta para a entrada uma vez só, com o motivo.
    property bool voltandoParaEntrada: false
    Connections {
        target: Api
        function onSessaoEncerrada(motivo) {
            if (janela.voltandoParaEntrada)
                return
            const atual = pilha.currentItem ? String(pilha.currentItem) : ""
            if (atual.startsWith("TelaEntrar") || atual.startsWith("TelaBoasVindas"))
                return
            janela.voltandoParaEntrada = true
            if (janela.rascunhosDaQueda.length > 0 && janela.estado.usuario)
                janela.quedaSemResposta = { quem: janela.estado.usuario.id, rascunhos: janela.rascunhosDaQueda }
            // 017 (desenho v2.2, A3): o último toque ainda pode não ter ido para os Rascunhos (a tela guarda sozinha um
            // instante depois). O núcleo ainda aceita guardar, no nome de quem estava, até outra pessoa entrar.
            const guardou = janela.guardarRascunhosDaPilha()
            // A guia acaba já: a tela que recebeu a recusa não mostra mais
            // "Não foi salvo" na faixa, que iria junto para a entrada.
            janela.largarGuia()
            Qt.callLater(() => {
                Tema.oculto = true
                janela.atualizarEstado()
                janela.trocarPara("TelaEntrar")
                // Num recado só: o erro sai da frente quando alguém entra, e leva a fila com ele.
                const recados = [motivo, janela.recadoDasPerguntas,
                                 guardou ? "" : "Parte do que estava sendo preenchido não pôde ser guardada."]
                janela.recadoDasPerguntas = ""
                janela.avisar(recados.filter(r => r !== "").join(" "), "erro")
                janela.voltandoParaEntrada = false
            })
        }
    }

    // Abre o banco à parte (0.9.15): um banco antigo é atualizado com cópia
    // e conferência, com a tela de espera, sem travar a janela.
    function abrirBanco() {
        espera.texto = "Abrindo o Rustinho…"
        espera.visible = true
        abrindo = true
        Sistema.abrir_em_segundo_plano()
    }

    // 010 (T009b, M-30): a loja deste computador é de antes da Beta (a ponte diz, pela recusa guardada).
    property bool lojaDeAntesDaBeta: false
    // 010 (T024b): a atualização falhou, os dados são de uma versão mais nova (a ponte diz, pela recusa guardada), e o
    // "Fechar o Rustinho" foi tocado.
    property bool atualizacaoFalhou: false
    property bool versaoMaisNova: false
    property bool fecharSemBackup: false
    property string erroDaLojaNova: ""
    property string avisoDepoisDeAbrir: ""
    function perguntarLojaNova() {
        dialogo.perguntar("Começar uma loja nova?",
                          "A loja nova começa vazia: sem peças, clientes nem vendas. Os dados desta loja não são "
                          + "apagados: ficam guardados neste computador, sem mudança, na pasta de dados do Rustinho "
                          + "(em \"lojas-guardadas\"). Para voltar a usá-los na versão em que a loja foi criada, chame "
                          + "o suporte.",
                          "Começar a loja nova", janela.comecarLojaNova, "principal", false)
    }
    function comecarLojaNova() {
        janela.erroDaLojaNova = ""
        if (!Sistema.comecar_loja_nova()) {
            // Outra operação rodando, ou a situação mudou: lê de novo.
            janela.erroGeral = ""
            janela.abrirBanco()
            return
        }
        // Parecer 95, M-1: a tela de erro (z 2000) fica por cima da espera (z 1800); ela sai antes, e o `onGuardou`
        // e o `onAberto` a repõem se for o caso.
        janela.erroGeral = ""
        espera.texto = "Guardando a loja antiga…"
        espera.visible = true
        janela.abrindo = true
    }

    Connections {
        target: Sistema
        function onGuardou(erro, pasta) {
            if (janela.fecharAoAbrir) {
                janela.fecharSemLojaAberta()
                return
            }
            espera.visible = false
            if (erro !== "") {
                janela.erroDaLojaNova = erro
            } else {
                janela.avisoDepoisDeAbrir = "Os dados da loja antiga ficaram guardados em \"" + pasta
                        + "\", na pasta de dados do Rustinho."
            }
            janela.erroGeral = ""
            janela.abrirBanco()
        }
        function onAberto(erro) {
            // O erro da abertura aparece de novo na próxima vez.
            if (erro !== "" && janela.fecharAoAbrir) {
                janela.fecharSemLojaAberta()
                return
            }
            janela.abrindo = false
            espera.visible = false
            janela.lojaDeAntesDaBeta = erro !== "" && Sistema.loja_de_antes_da_beta()
            janela.atualizacaoFalhou = erro !== "" && Sistema.atualizacao_falhou()
            janela.versaoMaisNova = erro !== "" && Sistema.dados_de_versao_mais_nova()
            if (erro !== "") {
                janela.erroGeral = erro
                marcarDiagnostico("Main.qml: estado COM ERRO")
                return
            }
            janela.erroDaLojaNova = ""
            if (janela.atualizarEstado())
                janela.iniciar()
            if (janela.avisoDepoisDeAbrir !== "") {
                janela.avisar(janela.avisoDepoisDeAbrir, "info")
                janela.avisoDepoisDeAbrir = ""
            }
            marcarDiagnostico("Main.qml: estado " + (janela.erroGeral === "" ? "lido" : "COM ERRO"))
            if (janela.fecharAoAbrir) {
                janela.fecharAoAbrir = false
                janela.close()
            }
        }
    }

    // 016 T089: qual desenho a janela usa (a placa de vídeo ou o processador), na saída do programa.
    // Serve para conferir a fluidez na máquina de quem usa sem perguntar nada.
    // Lido no conteúdo: no Qt 6.8.3 o GraphicsInfo da própria janela vem indefinido.
    readonly property int apiDoDesenho: contentItem.GraphicsInfo.api
    function anotarDesenho() {
        const nomes = {}
        nomes[GraphicsInfo.Unknown] = "desconhecido"
        nomes[GraphicsInfo.Software] = "processador"
        nomes[GraphicsInfo.OpenVG] = "OpenVG"
        nomes[GraphicsInfo.OpenGL] = "OpenGL"
        nomes[GraphicsInfo.Direct3D11] = "Direct3D 11"
        nomes[GraphicsInfo.Vulkan] = "Vulkan"
        nomes[GraphicsInfo.Metal] = "Metal"
        nomes[GraphicsInfo.Null] = "nenhum"
        if (GraphicsInfo.Direct3D12 !== undefined)
            nomes[GraphicsInfo.Direct3D12] = "Direct3D 12"
        const nome = nomes[apiDoDesenho] !== undefined ? nomes[apiDoDesenho] : ("api " + apiDoDesenho)
        console.info("DESENHO:" + JSON.stringify({ api: nome, placa: apiDoDesenho !== GraphicsInfo.Software
                                                                    && apiDoDesenho !== GraphicsInfo.Unknown }))
        // E no registro técnico (rustinho.log), para o suporte: o nome sai do número, no núcleo.
        Sistema.anotar_desenho(apiDoDesenho)
    }
    onApiDoDesenhoChanged: anotarDesenho()

    Component.onDestruction: {
        ServicosDaTela.desregistrar(janela)
    }

    Component.onCompleted: {
        ServicosDaTela.registrar(janela)
        Api.tratarRespostaTrabalho = (comando, dados, resposta) =>
            janela.copiasDeTrabalho.tratarResposta(comando, dados, resposta)
        if (textosDaTela && Qt.application.arguments.indexOf("--celular") >= 0)
            Tema.simularCelular = true
        anotarDesenho()
        marcarDiagnostico("Main.qml: início")
        janela.showMaximized()
        abrirBanco()
    }
}
