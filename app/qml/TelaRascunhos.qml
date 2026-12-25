import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// 016 T081 (pedido do dono, 09/12/2026): os Rascunhos numa tela própria, aberta pela pílula
// "Rascunhos" do Início. Aqui ficam as fichas que a pessoa deixou para depois (Anotar), o
// preenchimento em andamento deixado por um atalho e, para o gerente, os de quem foi desativado.
// Cada usuário vê só os seus. Vazia, a tela explica para que serve. Ao terminar uma ficha aberta
// daqui, o voltar traz de novo para esta tela (ela está embaixo na pilha e recarrega).
FocusScope {
    id: tela
    objectName: "telaRascunhos"
    readonly property var janela: ApplicationWindow.window
    readonly property string nomeNaNavegacao: "Rascunhos"
    property bool carregou: false
    property var trabalhos: ({
        meus: [],
        deOutroCaixa: [],
        deUsuariosDesativados: [],
        outrosAtivos: { usuariosComTrabalho: 0, totalTrabalhos: 0 },
        relogioRecuado: false
    })
    readonly property bool vazia: {
        const t = trabalhos || {}
        return !((t.meus && t.meus.length > 0)
                 || (t.deOutroCaixa && t.deOutroCaixa.length > 0)
                 || (t.deUsuariosDesativados && t.deUsuariosDesativados.length > 0)
                 || (t.outrosAtivos && t.outrosAtivos.totalTrabalhos > 0))
    }

    function carregar() {
        const t = Api.chamar("trabalho_listar")
        if (t.ok && t.dados) {
            trabalhos = t.dados
            janela.avisarVersoesConcorrentes(t.dados.meus)
        } else if (!t.ok)
            janela.avisar(t.erro, "erro")
        carregou = true
    }

    function aoEsc(daSeta) {
        janela.voltar()
    }

    function descartarMeuTrabalho(item) {
        janela.confirmar(
            "Descartar este rascunho?",
            "O rascunho “" + item.titulo + "” (" + item.tipoNome + ") será descartado e ficará anotado no histórico.",
            "Descartar rascunho",
            () => {
                const r = Api.chamar("trabalho_descartar", {
                    id: item.id, resumoEsperado: item.resumoSha256,
                    motivo: "Descartado pelo usuário nos Rascunhos"
                })
                if (r.ok) {
                    janela.avisar("Rascunho descartado.", "ok")
                    carregar()
                } else {
                    janela.avisar(r.erro, "erro")
                }
            },
            "perigo"
        )
    }

    function abrirTrabalhoDeDesativado(item) {
        motivoTrabalhoGerente.perguntar(
            "Abrir trabalho de " + item.usuarioNome + "?",
            "Este usuário está desativado. Como exceção de recuperação, o gerente pode abrir o rascunho “"
            + item.titulo + "” para conferir e concluir. O acesso fica registrado no histórico com o seu nome, o autor original e o motivo.",
            "Abrir rascunho",
            (m, pronto) => {
                janela.retomarTrabalhoDesativado(item, m, r => pronto(r))
            },
            "Motivo da abertura pelo gerente",
            "principal"
        )
    }

    function descartarTrabalhoDeDesativado(item) {
        motivoTrabalhoGerente.perguntar(
            "Descartar trabalho de " + item.usuarioNome + "?",
            "O rascunho “" + item.titulo + "” deixado pelo usuário desativado será descartado e ficará registrado no histórico com o seu nome e o motivo.",
            "Descartar rascunho",
            (m, pronto) => {
                janela.chamarGerente("trabalho_gerente_descartar",
                                    { id: item.id, resumoEsperado: item.resumoSha256, motivo: m }, r => {
                    pronto(r)
                    if (r.ok) {
                        janela.avisar("Rascunho do usuário desativado descartado.", "ok")
                        carregar()
                    } else {
                        janela.avisar(r.erro, "erro")
                    }
                })
            },
            "Motivo do descarte pelo gerente",
            "perigo"
        )
    }

    // 024 T001: o desenho de cada tipo de trabalho, o mesmo da função no menu, para achar o rascunho num olhar. Quem
    // dá o nome (tipoNome) é o núcleo; um tipo que esta tela não conhece ainda usa o desenho dos Rascunhos.
    readonly property var icones: ({
        "peca": "chave",
        "pessoa": "clientes",
        "venda": "carrinho",
        "receber": "barras",
        "os": "prancheta",
        "compra": "cesta",
        "guia": "nota",
        "devolucao": "trocas",
        "etiquetas": "impressora",
        "caixa": "registradora",
        "pendencias_xml": "tabela",
        "importacao": "documento",
        "janelinha": "lapis",
        "encomenda": "caixa",
        "financeiro": "pizza",
        "usuario": "pessoa",
        "configuracoes": "engrenagem"
    })

    function iconeDoTipo(tipo) {
        return icones[tipo] || "rascunho"
    }

    function situacaoTexto(m) {
        return "Guardado em " + m.atualizadoTexto
               + (m.situacao === "abandonado" ? " · Guardado há mais de 30 dias (abandonado)" : "")
               + (m.situacao === "sem_conserto" ? " · Estado ilegível (sem conserto)" : "")
               + (m.formatoIncompativel ? " · Formato incompatível com esta versão" : "")
               + (m.usouVersaoAnterior ? " · Recuperado da versão anterior íntegra" : "")
               + (m.conflitoBase ? " · " + m.motivoConflito : "")
               + (m.jaConcluida ? " · Operação já concluída" + (m.resumoConcluida ? " (" + m.resumoConcluida + ")" : "") : "")
    }

    function emVermelho(m) {
        return !!(m.conflitoBase || m.situacao === "sem_conserto" || m.formatoIncompativel)
    }

    StackView.onActivated: carregar()
    Component.onCompleted: carregar()

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.margem
        anchors.topMargin: Tema.margem - 12
        spacing: 14

        Cabecalho {
            titulo: "Rascunhos"
            subtitulo: "Fichas guardadas para terminar depois · nada definitivo é concluído sozinho"
            Layout.fillWidth: true
        }

        Flickable {
            ArrastoLista {}
            id: rolagem
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            contentWidth: width
            contentHeight: coluna.implicitHeight + 8
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: rolagem.contentHeight > rolagem.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }

            ColumnLayout {
                id: coluna
                width: rolagem.width
                spacing: 10

                // Vazia: explica para que serve (pedido do dono).
                Faixa {
                    objectName: "rascunhosVazio"
                    visible: tela.carregou && tela.vazia
                    titulo: "Nenhum rascunho guardado"
                    subtitulo: "Aqui ficam as fichas que você deixou para terminar depois."
                    Layout.fillWidth: true
                    Nota {
                        text: "Ao sair de uma ficha sem terminar (peça, cliente, recebimento…), escolha “Anotar”: ela fica guardada aqui, do jeito que estava. Quando voltar, toque em “Continuar” e complete o que falta."
                        font.pixelSize: 15
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                }

                Nota {
                    visible: !!(tela.trabalhos && tela.trabalhos.relogioRecuado)
                    readonly property bool ehAviso: true
                    ProtecaoAviso {}
                    text: "Atenção: o relógio deste computador parece ter voltado para trás em relação às gravações anteriores. Nenhum rascunho foi rebaixado para abandonado."
                    color: Tema.vermelho
                    font.pixelSize: 13
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }

                // Os meus.
                LinhasDaPagina {
                    modelo: tela.trabalhos && tela.trabalhos.meus ? tela.trabalhos.meus : []
                    spacing: 10
                    Layout.fillWidth: true
                    delegate: Rectangle {
                        id: linhaMeuTrabalho
                        required property var modelData
                        required property int index
                        readonly property bool par: (index + 1) % 2 === 0
                        Layout.fillWidth: true
                        radius: Tema.raioCampo
                        color: Tema.faixa(par, Tema.vela(0.45), Tema.vela(0.25))
                        palette.window: Tema.superficie(color)
                        implicitHeight: mioloMeuTrabalho.implicitHeight + 16
                        Icone {
                            objectName: "iconeDoRascunho"
                            x: 12
                            y: 10
                            nome: tela.iconeDoTipo(modelData.tipo)
                            tamanho: 24
                            cor: Tema.tintaDaFaixa(linhaMeuTrabalho.par)
                        }
                        GridLayout {
                            id: mioloMeuTrabalho
                            x: 48
                            y: 8
                            width: linhaMeuTrabalho.width - 60
                            columns: Tema.estreito ? 1 : 2
                            columnSpacing: 12
                            rowSpacing: 8
                            ColumnLayout {
                                spacing: 2
                                Layout.fillWidth: true
                                Text {
                                    text: modelData.tipoNome + " · " + modelData.titulo
                                    textFormat: Text.PlainText
                                    color: Tema.tintaDaFaixa(linhaMeuTrabalho.par)
                                    font.family: Tema.titulo
                                    font.weight: Font.Bold
                                    font.pixelSize: 17
                                    wrapMode: Text.WordWrap
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: (modelData.emAndamento ? "Em andamento · " : "") + tela.situacaoTexto(modelData)
                                    textFormat: Text.PlainText
                                    color: tela.emVermelho(modelData) ? Tema.vermelhoDaFaixa(linhaMeuTrabalho.par)
                                                                      : Tema.tintaSuaveDaFaixa(linhaMeuTrabalho.par)
                                    font.family: Tema.serifa
                                    font.italic: true
                                    font.pixelSize: 13
                                    wrapMode: Text.WordWrap
                                    Layout.fillWidth: true
                                }
                            }
                            Flow {
                                spacing: 8
                                Layout.alignment: Tema.estreito ? Qt.AlignLeft : Qt.AlignRight | Qt.AlignVCenter
                                Botao {
                                    text: modelData.jaConcluida ? "Ver conclusão" : "Continuar"
                                    tipo: "principal"
                                    altura: 38
                                    enabled: modelData.situacao !== "sem_conserto" && !modelData.formatoIncompativel
                                    onClicked: tela.janela.retomarTrabalho(modelData)
                                }
                                Botao {
                                    // T081: o preenchimento em andamento (deixado por um atalho) não se descarta daqui.
                                    visible: !modelData.emAndamento
                                    text: "Descartar"
                                    tipo: "secundario"
                                    altura: 38
                                    onClicked: tela.descartarMeuTrabalho(modelData)
                                }
                            }
                        }
                    }
                }

                // DR-6 / REC-4: rascunhos vindos num backup restaurado de outro caixa.
                ColumnLayout {
                    visible: !!(tela.trabalhos && tela.trabalhos.deOutroCaixa && tela.trabalhos.deOutroCaixa.length > 0)
                    spacing: 6
                    Layout.fillWidth: true
                    Layout.topMargin: 6
                    Nota {
                        text: "Rascunhos do computador anterior, vindos no backup restaurado. Nada muda sozinho; quem começou pode descartar:"
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                    LinhasDaPagina {
                        modelo: tela.trabalhos && tela.trabalhos.deOutroCaixa ? tela.trabalhos.deOutroCaixa : []
                        spacing: 6
                        Layout.fillWidth: true
                        delegate: RowLayout {
                            required property var modelData
                            spacing: 8
                            Layout.fillWidth: true
                            Nota {
                                text: "• " + modelData.tipoNome + " · " + modelData.titulo + " (do computador anterior · guardado em " + modelData.atualizadoTexto + ")"
                                font.pixelSize: 13
                                wrapMode: Text.WordWrap
                                Layout.fillWidth: true
                            }
                            Botao {
                                visible: !!(tela.janela && tela.janela.estado.usuario && modelData.usuarioId === tela.janela.estado.usuario.id)
                                text: "Descartar"
                                tipo: "secundario"
                                altura: 38
                                onClicked: tela.descartarMeuTrabalho(modelData)
                            }
                        }
                    }
                }

                // DR-3: para o gerente, só a existência de rascunhos de outros usuários ativos.
                Nota {
                    visible: !!(tela.trabalhos && tela.trabalhos.outrosAtivos && tela.trabalhos.outrosAtivos.totalTrabalhos > 0)
                    text: {
                        const o = tela.trabalhos && tela.trabalhos.outrosAtivos ? tela.trabalhos.outrosAtivos : { totalTrabalhos: 0, usuariosComTrabalho: 0 }
                        return "Há " + o.totalTrabalhos + (o.totalTrabalhos === 1 ? " rascunho guardado de " : " rascunhos guardados de ")
                               + o.usuariosComTrabalho + (o.usuariosComTrabalho === 1 ? " outro usuário ativo" : " outros usuários ativos")
                               + " neste caixa (cada usuário abre só os seus)."
                    }
                    font.pixelSize: 13
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                    Layout.topMargin: 6
                }

                // 7b / REC-2: rascunhos de usuários desativados (exceção do gerente, registrada no histórico).
                ColumnLayout {
                    visible: !!(tela.trabalhos && tela.trabalhos.deUsuariosDesativados && tela.trabalhos.deUsuariosDesativados.length > 0)
                    spacing: 6
                    Layout.fillWidth: true
                    Layout.topMargin: 6
                    Nota {
                        text: "Rascunhos deixados por usuários desativados (acesso do gerente com senha e registro no histórico):"
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                    LinhasDaPagina {
                        modelo: tela.trabalhos && tela.trabalhos.deUsuariosDesativados ? tela.trabalhos.deUsuariosDesativados : []
                        spacing: 6
                        Layout.fillWidth: true
                        delegate: Rectangle {
                            id: linhaDesativado
                            required property var modelData
                            required property int index
                            readonly property bool par: (index + 1) % 2 === 0
                            Layout.fillWidth: true
                            radius: Tema.raioCampo
                            color: Tema.faixa(par, Tema.vela(0.45), Tema.vela(0.25))
                            palette.window: Tema.superficie(color)
                            implicitHeight: mioloDesativado.implicitHeight + 14
                            Icone {
                                objectName: "iconeDoRascunho"
                                x: 12
                                y: 9
                                nome: tela.iconeDoTipo(modelData.tipo)
                                tamanho: 24
                                cor: Tema.tintaDaFaixa(linhaDesativado.par)
                            }
                            GridLayout {
                                id: mioloDesativado
                                x: 48
                                y: 7
                                width: linhaDesativado.width - 60
                                columns: Tema.estreito ? 1 : 2
                                columnSpacing: 12
                                rowSpacing: 6
                                ColumnLayout {
                                    spacing: 2
                                    Layout.fillWidth: true
                                    Text {
                                        text: modelData.usuarioNome + " (desativado) · " + modelData.tipoNome + " · " + modelData.titulo
                                        textFormat: Text.PlainText
                                        color: Tema.tintaDaFaixa(linhaDesativado.par)
                                        font.family: Tema.titulo
                                        font.weight: Font.Bold
                                        font.pixelSize: 16
                                        wrapMode: Text.WordWrap
                                        Layout.fillWidth: true
                                    }
                                    Text {
                                        text: tela.situacaoTexto(modelData)
                                        textFormat: Text.PlainText
                                        color: tela.emVermelho(modelData) ? Tema.vermelhoDaFaixa(linhaDesativado.par)
                                                                          : Tema.tintaSuaveDaFaixa(linhaDesativado.par)
                                        font.family: Tema.serifa
                                        font.italic: true
                                        font.pixelSize: 13
                                        wrapMode: Text.WordWrap
                                        Layout.fillWidth: true
                                    }
                                }
                                Flow {
                                    spacing: 8
                                    Layout.alignment: Tema.estreito ? Qt.AlignLeft : Qt.AlignRight | Qt.AlignVCenter
                                    Botao {
                                        text: modelData.jaConcluida ? "Ver conclusão" : "Abrir como gerente"
                                        tipo: "principal"
                                        altura: 36
                                        enabled: modelData.situacao !== "sem_conserto" && !modelData.formatoIncompativel
                                        onClicked: tela.abrirTrabalhoDeDesativado(modelData)
                                    }
                                    Botao {
                                        text: "Descartar como gerente"
                                        tipo: "secundario"
                                        altura: 36
                                        onClicked: tela.descartarTrabalhoDeDesativado(modelData)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    PerguntaMotivo {
        id: motivoTrabalhoGerente
    }
}
