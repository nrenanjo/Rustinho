import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Metas mensais (padrão) ou semanais, da loja ou de um vendedor: realizado,
// meta, diferença e percentual atingido.
Painel {
    id: janelinha
    // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
    titulo: guardaMeta.acessoEncerrado && guardaMeta.falhou
            ? "Seu acesso terminou. Não consegui guardar a meta. Volte para anotar ou descartar." : "Metas"
    tamanhoTitulo: janelinha.estreita ? Tema.letra.numero.pixelSize : Tema.letra.tituloJanelinha.pixelSize
    property var metas: []
    property var vendedores: []
    property string erro: ""
    signal mudou()
    width: Math.min(Tema.medida.janelinhaLista, Tema.largura - 2 * Tema.e3)
    height: Math.min(Tema.medida.janelinhaLista - Tema.medida.alvo, alturaMaxima)
    readonly property bool estreita: width < Tema.medida.janelinha

    readonly property var indicadores: [
        { id: "vendas", nome: "Vendas líquidas (R$)" },
        { id: "lucro_bruto", nome: "Lucro bruto (R$)" },
        { id: "margem", nome: "Margem bruta (%)" },
        { id: "quantidade", nome: "Quantidade de vendas" }
    ]

    readonly property bool trocar: metas.some(m => m.periodo === (periodo.indice === 1 ? "semana" : "mes")
        && m.indicador === indicadores[indicador.indice]?.id && m.vendedorId === (vendedores[quem.indice - 1]?.id || ""))

    function tirar(m) {
        ServicosDaTela.confirmar("Tirar esta meta?", [m.indicadorNome, m.periodoRotulo, m.vendedor].join(" · "), "Tirar",
            () => janelinha.salvar(m.periodo, m.indicador, m.vendedorId, ""), "perigo", false)
    }
    function carregar() {
        const r = Api.chamar("dre_metas")
        metas = r.ok ? r.dados : []
        if (!r.ok)
            erro = r.erro
    }
    readonly property var guardaDoPainel: guardaMeta
    property string inicio: ""
    function campos() {
        const v = quem.indice > 0 ? vendedores[quem.indice - 1] : null
        return { periodo: periodo.indice, indicador: indicador.indice, vendedorId: v ? v.id : "", valor: valor.texto }
    }
    RascunhoDaTela {
        id: guardaMeta
        permissaoDaArea: "resultados"
        janelinhaVinculada: janelinha
        tipo: "janelinha"
        alvo: () => "dre_meta_salvar"
        titulo: () => "Metas"
        ondeDescarta: "Metas"
        retrato: () => janelinha.campos()
        temOQueGuardar: () => JSON.stringify(janelinha.campos()) !== janelinha.inicio
    }
    ConferirConsulta {
        proteger: [janelinha]
        running: janelinha.visible
        onConferir: guardaMeta.conferirPainel()
    }
    voltarUmPasso: () => guardaMeta.sairDoPainel()
    onAboutToHide: guardaMeta.pararCampos()
    function abrir(aberto, outroId) {
        if (!guardaMeta.podeAbrirPainel())
            return
        erro = ""
        const d = guardaMeta.lerCampos(aberto, outroId)
        const u = Api.chamar("usuarios_listar")
        let ativos = u.ok ? u.dados.filter(x => x.ativo) : []
        if (d && d.vendedorId && !ativos.some(v => v.id === d.vendedorId)) {
            ativos = ativos.concat([{id: d.vendedorId, nome: "Vendedor indisponível", ausente: true}])
            erro = "Confira de quem é a meta. O vendedor não está na lista."
        }
        vendedores = ativos
        valor.texto = ""
        periodo.indice = 0
        indicador.indice = 0
        quem.indice = 0
        inicio = JSON.stringify(campos())
        if (d) {
            periodo.indice = d.periodo
            indicador.indice = d.indicador
            quem.indice = d.vendedorId ? ativos.findIndex(v => v.id === d.vendedorId) + 1 : 0
            valor.texto = d.valor
        }
        guardaMeta.iniciarCampos()
        carregar()
        open()
    }
    // depois(): só quando gravou (a senha do gerente pode ser pedida antes, D-09).
    function salvar(periodo, indicador, vendedorId, v, depois) {
        const pedido = { periodo: periodo, indicador: indicador, vendedorId: vendedorId, valor: v }
        // Remover uma meta da lista não conclui o formulário ainda em edição.
        if (depois) {
            if (!guardaMeta.acompanhando || !guardaMeta.gravarCampos(false))
                return
            if (guardaMeta.rascunhoId)
                pedido.trabalhoId = guardaMeta.rascunhoId
        }
        const enviada = depois ? guardaMeta.camposAtuais : ""
        const mensagem = !depois ? "Meta tirada." : trocar ? "Meta trocada." : "Meta salva."
        ServicosDaTela.chamarGerente("dre_meta_salvar", pedido, r => {
            if (!r.ok) {
                erro = r.erro
                return
            }
            erro = ""
            metas = r.dados
            mudou()
            ServicosDaTela.avisar(mensagem, "ok")
            if (!depois || !guardaMeta.acompanhando || (pedido.trabalhoId || "") !== guardaMeta.rascunhoId)
                return
            if (enviada === guardaMeta.camposAtuais) {
                depois()
                inicio = JSON.stringify(campos())
            }
            if (pedido.trabalhoId) {
                const fim = Api.chamar("trabalho_concluir", { id: pedido.trabalhoId, tipo: guardaMeta.tipo, alvoId: guardaMeta.alvo() })
                if (!fim.ok)
                    erro = "Meta salva. Confira a conclusão em Rascunhos."
                guardaMeta.zerar()
            }
            guardaMeta.gravarCampos(false)
        })
    }

    contentItem: ColumnLayout {
        visible: !guardaMeta.acessoEncerrado
        enabled: visible && guardaMeta.desativadoId === ""
        spacing: Tema.e3
        Flickable {
            ArrastoLista {}
            id: rolagemDasMetas
            objectName: "rolagemDasMetas"
            SeguirFoco { rolagem: rolagemDasMetas }
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: width
            contentHeight: mioloMetas.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}

            ColumnLayout {
                id: mioloMetas
                width: rolagemDasMetas.width - (rolagemDasMetas.contentHeight > rolagemDasMetas.height ? Tema.medida.entreNumeros : 0)
                spacing: Tema.e3

                Nota {
                    text: "Mensal: do dia 1 até hoje. Semanal: de segunda até hoje. Vendas líquidas = vendas concluídas e não canceladas, já com desconto."
                    font: Tema.letra.apoio
                    Layout.fillWidth: true
                }
                ColumnLayout {
                    id: listaMetas
                    visible: janelinha.metas.length > 0
                    spacing: Tema.e2
                    Layout.fillWidth: true
                    Repeater {
                        model: janelinha.metas
                        delegate: SuperficieCartao {
                            id: meta
                            required property var modelData
                            required property int index
                            Layout.fillWidth: true
                            implicitHeight: col.implicitHeight + 2 * Tema.e4
                            color: Tema.cartaoAlternado((index + 1) % 2 === 0)
                            ColumnLayout {
                                id: col
                                anchors.fill: parent
                                anchors.margins: Tema.e4
                                spacing: Tema.e2
                                RowLayout {
                                    spacing: Tema.e2
                                    Layout.fillWidth: true
                                    Text {
                                        text: meta.modelData.indicadorNome
                                        textFormat: Text.PlainText
                                        color: Tema.tintaNo(meta.color)
                                        font: Tema.letra.tituloCartao
                                        wrapMode: Text.Wrap
                                        Layout.fillWidth: true
                                    }
                                    Botao {
                                        text: "Tirar"
                                        tipo: "perigoSuave"
                                        pequeno: true
                                        onClicked: janelinha.tirar(meta.modelData)
                                    }
                                }
                                Nota {
                                    text: [meta.modelData.periodoRotulo, meta.modelData.vendedor].filter(Boolean).join(" · ")
                                    font: Tema.letra.apoio
                                    Layout.fillWidth: true
                                }
                                Linha {
                                    Layout.fillWidth: true
                                    Text {
                                        textFormat: Text.PlainText
                                        text: meta.modelData.percentual ? Tema.pct(meta.modelData.percentual) + " da meta" : "—"
                                        color: meta.modelData.atingida ? Tema.verdeEscuroNo(meta.color) : Tema.tintaNo(meta.color)
                                        font: Tema.letra.tituloCartao
                                        Layout.fillWidth: true
                                    }
                                    Chip { texto: meta.modelData.atingida ? "Meta atingida" : ""; funcao: "certo" }
                                }
                                Rectangle {
                                    Layout.fillWidth: true
                                    implicitHeight: Tema.e2
                                    radius: height / 2
                                    color: Tema.campo
                                    Rectangle {
                                        width: parent.width * meta.modelData.parte
                                        height: parent.height
                                        radius: parent.radius
                                        color: meta.modelData.atingida ? Tema.verdeEscuro : Tema.acao
                                    }
                                }
                                Nota {
                                    readonly property var m: meta.modelData
                                    readonly property bool esconder: Tema.ocultarGrupo("resultados") && m.unidade !== "vendas"
                                    text: "Realizado " + (esconder ? "•••" : m.realizado) + " de " + (esconder ? "•••" : m.meta)
                                          + (!m.diferenca || esconder ? "" : m.atingida ? " · diferença " + m.diferenca
                                             : " · faltam " + m.diferenca.replace("-", ""))
                                    color: Tema.tintaSuaveNo(meta.color)
                                    font: Tema.letra.corpo
                                    wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                }
                            }
                        }
                    }
                }
                Nota {
                    visible: janelinha.metas.length === 0
                    text: "Nenhuma meta ainda."
                    font: Tema.letra.apoio
                    Layout.fillWidth: true
                }
                Rotulo {
                    text: janelinha.trocar ? "Trocar a meta" : "Nova meta"
                    wrapMode: Text.WordWrap
                    elide: Text.ElideNone
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                }
                GridLayout {
                    columns: janelinha.estreita ? 1 : 2
                    columnSpacing: Tema.e3
                    rowSpacing: Tema.e3
                    Layout.fillWidth: true
                    Selecao {
                        id: periodo
                        rotulo: "Período"
                        modelo: ["Mensal", "Semanal"]
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                    }
                    Selecao {
                        id: indicador
                        rotulo: "Indicador"
                        modelo: janelinha.indicadores.map(x => x.nome)
                        Layout.preferredWidth: 1
                        Layout.fillWidth: true
                    }
                    Selecao {
                        id: quem
                        rotulo: "De quem"
                        modelo: ["Loja"].concat(janelinha.vendedores.map(v => v.nome))
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                    }
                    Campo {
                        id: valor
                        grupoPrivado: indicador.indice === 3 ? "" : "resultados"
                        rotulo: indicador.indice === 2 ? "Meta (%)" : indicador.indice === 3 ? "Meta (vendas)" : "Meta (R$)"
                        numerico: true
                        maximo: 14
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        onConfirmado: salvarBotao.clicked()
                    }
                }
                TextoErro { text: janelinha.erro; Layout.fillWidth: true }
            }
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: Tema.e3
            Item { Layout.fillWidth: true }
            Botao {
                id: salvarBotao
                text: janelinha.trocar ? "Trocar a meta" : "Salvar meta"
                icone: "check"
                onClicked: {
                    if (quem.indice < 0 || (quem.indice > 0 && janelinha.vendedores[quem.indice - 1]?.ausente)) {
                        janelinha.erro = "Escolha de quem é a meta antes de salvar."
                        return
                    }
                    // O núcleo usa o valor vazio ou zero para tirar. Só Tirar, com
                    // confirmação, pode apagar a meta que já está cadastrada.
                    if (!/[1-9]/.test(valor.texto)) {
                        janelinha.erro = "Digite uma meta maior que zero." + (janelinha.trocar ? " Para remover a meta, escolha Tirar." : "")
                        valor.focar()
                        return
                    }
                    const vend = quem.indice > 0 ? janelinha.vendedores[quem.indice - 1].id : ""
                    janelinha.salvar(periodo.indice === 1 ? "semana" : "mes", janelinha.indicadores[indicador.indice].id, vend, valor.texto,
                                     () => valor.texto = "")
                }
            }
        }
    }
}
