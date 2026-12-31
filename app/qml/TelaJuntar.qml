import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Primeira vez num caixa novo: em vez de começar do zero, entra na loja e
// recebe tudo de outro caixa (usuários, peças, clientes, estoque...).
// 0.9.19 (protocolo 4, A6/D1): a entrada é pelo convite que o gerente gera num
// caixa da loja, conferindo o código deste caixa; a senha da rede não basta.
FocusScope {
    id: tela
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Juntar este caixa"
    property var sync: null
    property bool procurando: false
    // O código deste caixa (o gerente confere ao gerar o convite). Vem do
    // núcleo pelo caminho demorado: abrir a identidade custa (DT-P4-30).
    property string codigo: ""
    property bool cofreSistema: true
    property string erroDoCodigo: ""

    // FALHA-01 (V01a): voltar desfaz a tentativa inteira (troca de dados
    // desligada, endereços da rede, o que já tinha chegado da loja).
    function desistir() {
        tela.procurando = false
        const r = Api.chamar("sync_desistir_juntar")
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        ServicosDaTela.atualizarEstado()
        ServicosDaTela.trocarPara("TelaBoasVindas")
    }
    // A seta e o Esc fazem o mesmo: desistem e voltam às boas-vindas (o
    // botão "Voltar" saiu na correção definitiva do botão de retorno,
    // 07/11/2026). H24 (DP-28, diretriz §7: confirmar o irreversível): se já
    // chegou algum dado da loja, os dois perguntam antes (desistir apaga daqui
    // o que chegou); sem dado chegado, desistem direto, como antes. O estado é
    // lido na hora (pode ter chegado depois da última leitura); sem conseguir
    // ler, pergunta.
    function aoEsc(daSeta) {
        const r = Api.chamar("sync_ler")
        if (r.ok && !r.dados.chegouDado) {
            desistir()
            return
        }
        ServicosDaTela.confirmar("Desistir de juntar este caixa?",
                              "Parte dos dados da loja já chegou a este " + Tema.aparelho
                              + ". Se desistir, o que chegou é apagado daqui; no outro caixa nada muda.",
                              "Desistir", () => tela.desistir(), "perigo")
    }

    // O código deste caixa (cria a identidade dele na primeira vez).
    function pedirCodigo() {
        tela.erroDoCodigo = ""
        Api.chamarDemorado("p4_identidade", {}, "Preparando o código deste " + Tema.aparelho + "…", r => {
            if (r.ok) {
                tela.codigo = r.dados.codigoPedido
                tela.cofreSistema = r.dados.cofreSistema
                convite.focarSempre()
            } else {
                tela.erroDoCodigo = r.erro
            }
        })
    }

    // Aberta de novo no meio de uma tentativa (o programa fechou): continua
    // esperando os dados da loja. Senão, prepara o código deste caixa.
    Component.onCompleted: {
        const salvo = acesso.ler()
        if (typeof salvo.endereco === "string")
            endereco.texto = salvo.endereco
        const estado = ServicosDaTela.estado
        if (estado.juntando)
            procurando = true
        else
            Qt.callLater(tela.pedirCodigo)
    }

    function entrar() {
        convite.erro = ""
        endereco.erro = ""
        if (convite.texto.trim() === "") {
            convite.erro = "Digite o convite que aparece na tela do gerente."
            convite.focarSempre()
            return
        }
        Api.chamarDemorado("p4_juntar_com_convite", { convite: convite.texto, enderecos: endereco.texto },
                           "Entrando na loja…", r => {
            if (r.ok) {
                convite.texto = ""
                tela.sync = r.dados
                tela.procurando = true
                ServicosDaTela.atualizarEstado()
                // Os campos somem: o foco fica na tela (o Esc continua chegando a ela).
                tela.forceActiveFocus()
            } else {
                const alvo = r.campo === "enderecos" ? endereco : convite
                alvo.erro = r.erro
                alvo.focarSempre()
            }
        })
    }

    Timer {
        interval: 2000
        repeat: true
        running: tela.procurando
        onTriggered: {
            const r = Api.chamar("sync_ler")
            if (!r.ok)
                return
            tela.sync = r.dados
            if (r.dados.usuarios > 0) {
                tela.procurando = false
                acesso.guardar(null)
                ServicosDaTela.atualizarEstado()
                ServicosDaTela.avisar("Pronto: os dados da loja chegaram.", "ok")
                ServicosDaTela.trocarPara("TelaEntrar")
            }
        }
    }

    MolduraDeAcesso {
        id: acesso
        anchors.fill: parent
        chave: "TelaJuntar"
        readonly property var daLoja: ServicosDaTela.estado
        readonly property string loja: daLoja.loja || ""
        readonly property string caixa: daLoja.caixa || ""
        legenda: tela.procurando ? loja + (loja && caixa ? " · " : "") + caixa : "Caixas da loja"
        explicacao: tela.procurando ? "" : instrucoes.text
        TopoComSeta {
            id: topoDaJuntar
            Layout.fillWidth: true
            titulo: tela.procurando ? "Recebendo os dados da loja" : "Juntar este caixa"
            tamanhoTitulo: Tema.letra.tituloJanelinha.pixelSize
            tamanhoSeta: Tema.medida.setaJanelinha
            descidaSeta: 0
            onVoltar: ServicosDaTela.retornar(true)
        }
        ColumnLayout {
            visible: !tela.procurando
            Layout.fillWidth: true
            spacing: acesso.estreita || acesso.media || Tema.baixo ? Tema.e2 : Tema.e3
            Titulo {
                text: "1. Mostre este código ao gerente"
                font: Tema.letra.tituloCartao
                Layout.fillWidth: true
            }
            Campo {
                id: campoCodigo
                objectName: "codigoDesteCaixa"
                visible: tela.codigo !== ""
                rotulo: "Código deste " + Tema.aparelho
                texto: tela.codigo
                somenteLeitura: true
                tamanhoFonte: Tema.medida.selo
                altura: Tema.medida.campo + Tema.e2
                Layout.fillWidth: true
            }
            Nota {
                visible: tela.codigo !== ""
                font: Tema.letra.apoio
                text: "No caixa da loja, o gerente abre Configurações › Simultaneidade › Caixas. "
                      + "Em Segurança dos caixas, escolhe Aprovar caixa novo, digita este código e o nome do novo caixa e toca em Gerar convite."
                Layout.fillWidth: true
            }
            Nota {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                visible: tela.codigo !== "" && !tela.cofreSistema
                text: "Este computador não tem o cofre de senhas do sistema. A identidade deste caixa fica "
                      + "protegida dentro da pasta do Rustinho: não copie essa pasta para outro computador."
                font: Tema.letra.apoio
                Layout.fillWidth: true
            }
            Nota {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                visible: tela.erroDoCodigo !== ""
                text: "Não deu para preparar o código deste " + Tema.aparelho + ": " + tela.erroDoCodigo
                color: Tema.vermelho
                Layout.fillWidth: true
            }
            Botao {
                visible: tela.erroDoCodigo !== ""
                text: "Tentar de novo"
                tipo: "secundario"
                onClicked: tela.pedirCodigo()
            }
            Titulo {
                text: "2. Digite o convite"
                font: Tema.letra.tituloCartao
                Layout.fillWidth: true
            }
            Campo {
                id: convite
                objectName: "conviteDaLoja"
                rotulo: "Convite do gerente"
                dica: "Válido por 10 minutos"
                podeColar: true
                // No celular, o convite também vem pelo QR da tela do gerente.
                camera: true
                maximo: 400
                Layout.fillWidth: true
                onConfirmado: tela.entrar()
            }
            Campo {
                id: endereco
                onEditado: acesso.guardar(texto ? {endereco: texto} : null)
                rotulo: "Endereço do caixa da loja (só se não achar sozinho)"
                dica: acesso.estreita ? "Ex.: 192.168.0.12" : "Aparece junto do convite. Ex.: 192.168.0.12"
                maximo: 300
                Layout.fillWidth: true
                onConfirmado: tela.entrar()
            }
            Botao {
                text: "Entrar na loja"
                icone: "direita"
                Layout.fillWidth: true
                onClicked: tela.entrar()
            }
            Nota {
                id: instrucoes
                visible: acesso.estreita
                text: acesso.estreita ? "Use a mesma versão do Rustinho nos dois caixas e conecte os dois à mesma rede."
                      : "Este " + Tema.aparelho + " vai receber os dados da loja, incluindo usuários, peças, clientes e estoque. "
                        + "Abra a mesma versão do Rustinho nos dois caixas e conecte os dois à mesma rede por Wi-Fi ou cabo."
                font: Tema.letra.apoio
                Layout.fillWidth: true
            }
        }
        ColumnLayout {
            visible: tela.procurando
            Layout.fillWidth: true
            spacing: Tema.e3
            Chip {
                texto: "Convite aceito"
                funcao: "certo"
                Layout.fillWidth: true
                Layout.preferredHeight: Tema.medida.botao
            }
            Nota {
                visible: !tela.sync || tela.sync.pares.length === 0
                text: !tela.sync || tela.sync.pares.length === 0
                      ? "A entrada foi aprovada. Esperando o caixa da loja mandar os dados: deixe os dois com o Rustinho aberto. Endereço deste " + Tema.aparelho + ": " + (tela.sync ? tela.sync.meuEndereco : "")
                      : ""
                Layout.fillWidth: true
            }
            Repeater {
                model: tela.sync ? tela.sync.pares : []
                delegate: LinhaBase {
                    id: faixaDaLista
                    required property var modelData
                    required property int index
                    Layout.fillWidth: true
                    ordemDaLinha: index
                    nomeDaLinha: conteudoDaFaixa.text
                    recebeTrave: false
                    Text {
                        id: conteudoDaFaixa
                        readonly property bool ehAviso: true
                        ProtecaoAviso { visible: !!faixaDaLista.modelData.erro }
                        Layout.fillWidth: true
                        text: (modelData.nome || "Caixa") + " (" + modelData.endereco + ")" + (modelData.erro ? " · " + modelData.erro : "")
                        textFormat: Text.PlainText
                        color: modelData.erro ? Tema.vermelho : faixaDaLista.corDoTexto
                        font: Tema.letra.lista
                        wrapMode: Text.Wrap
                    }
                }
            }
            // A troca não informa totais nem a ordem de chegada dos cadastros.
            Progresso {
                texto: tela.sync?.chegouDado ? "Recebendo usuários, peças e clientes…" : "Aguardando os dados da loja…"
                Layout.fillWidth: true
            }
            Nota {
                text: "Mantenha os dois computadores ligados até terminar."
                Layout.fillWidth: true
            }
            LinkAcao {
                text: "Desistir de juntar este caixa"
                Layout.fillWidth: true
                onClicked: tela.aoEsc()
            }
        }
    }

    // O foco: no convite quando ele está à vista; senão, na própria tela — sem foco
    // nenhum, o Esc não chegaria à pilha de telas (H24: com dado chegado, o Esc pergunta).
    StackView.onActivated: {
        if (!tela.procurando && tela.codigo !== "")
            convite.focarSempre()
        else
            tela.forceActiveFocus()
    }
}
