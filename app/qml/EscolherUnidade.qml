import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Lista das unidades de medida para escolher (e criar uma nova).
// Ordem (Seção 6 do padrão, 0.9.18; a regra fica no núcleo, unidades.rs):
// 1ª linha = as 5 com mais peças ativas; 2ª linha = 6º ao 10º do cadastro e,
// entrando pela direita, as até 5 mais vendidas nas últimas 24 horas (T = a
// abertura da pílula Peças); depois, todas as outras pela sigla. Até 5
// botões por linha no computador e 3 no celular: cada grupo começa numa
// linha nova e a sequência não muda.
Painel {
    id: escolher
    // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
    titulo: "Unidade"
    property var lista: []
    property string atual: ""
    // T da janela de 24 horas (RFC 3339). Vazio: o núcleo usa agora.
    property string referencia: ""
    // FALHA-04: chave da unidade nova (nova a cada vez que a janela abre).
    property string chave: ""
    signal escolhida(string sigla)
    width: Math.min(620, Tema.largura - 24)
    readonly property int colunas: Tema.celular ? 3 : 5
    readonly property real larguraBotao: Math.floor((rolagem.width - 6 * (colunas - 1)) / colunas)
    readonly property var linha1: lista.filter(u => u.linha === 1)
    readonly property var linha2: lista.filter(u => u.linha === 2)
    readonly property var demais: lista.filter(u => u.linha !== 1 && u.linha !== 2)

    function abrirCom(sigla, instante) {
        chave = Api.novaChave()
        atual = sigla
        referencia = instante || ""
        carregar()
        sigla_.texto = ""
        descricao.texto = ""
        fracionada.checked = false
        sigla_.erro = ""
        descricao.erro = ""
        open()
    }
    function carregar() {
        const r = Api.chamar("unidades_listar", { referencia: escolher.referencia })
        if (r.ok)
            lista = r.dados
    }
    function criar() {
        sigla_.erro = ""
        descricao.erro = ""
        // R24 (DP-23, decisão do proprietário de 25/11/2026): criar uma
        // unidade fracionada pede a senha do gerente (a inteira, não).
        janela.chamarGerente("unidade_salvar", { sigla: sigla_.texto, descricao: descricao.texto, fracionada: fracionada.checked }, r => {
            if (!r.ok) {
                if (r.campo === "gerente")
                    janela.avisar(r.erro, "erro")
                else
                    (r.campo === "descricao" ? descricao : sigla_).erro = r.erro
                return
            }
            lista = r.dados.lista
            escolher.escolhida(r.dados.sigla)
            close()
        }, chave)
    }
    // 016 T074 (D-T074, D-T074b): a lixeira do cartão abre a confirmação. Se alguma peça usa a unidade, a
    // confirmação pede a que fica no lugar; apagar pede a senha do gerente (o núcleo confere tudo de novo).
    function pedirApagar(sigla) {
        const r = Api.chamar("unidade_uso", { sigla: sigla })
        if (!r.ok) {
            janela.avisar(r.erro, "erro")
            return
        }
        apagarUnidade.abrirCom(sigla, r.dados.pecas)
    }
    function apagar(sigla, substituta) {
        janela.chamarGerente("unidade_apagar", { sigla: sigla, substituta: substituta }, r => {
            if (!r.ok) {
                // Revisão 35, achado 3: o núcleo viu peças que a tela não viu (outro caixa mudou a unidade de uma
                // peça depois que a confirmação abriu). Relê o uso: a confirmação passa a pedir a que fica no lugar.
                if (r.campo === "substituta") {
                    const uso = Api.chamar("unidade_uso", { sigla: sigla })
                    if (uso.ok)
                        apagarUnidade.pecas = uso.dados.pecas
                }
                janela.avisar(r.erro, "erro")
                return
            }
            apagarUnidade.close()
            lista = r.dados.lista
            const n = r.dados.pecas
            // Revisão 35, achado 4: a peça aberta usava a unidade apagada. Ela passa para a que ficou no lugar ou,
            // sem nenhuma peça salva na unidade, para a UN (que nunca é apagada); antes, a ficha guardava a sigla
            // apagada e o salvar a criava de novo.
            const aberta = escolher.atual === sigla ? (r.dados.substituta || "UN") : ""
            janela.avisar("Unidade " + sigla + " apagada."
                          + (n > 0 ? " " + (n === 1 ? "1 peça passou" : n + " peças passaram") + " para a unidade "
                                     + r.dados.substituta + "."
                                   : aberta ? " A peça aberta ficou com a unidade " + aberta + "." : ""), "ok")
            if (aberta) {
                escolher.atual = aberta
                escolher.escolhida(aberta)
            }
        }, Api.novaChave())
    }

    Painel {
        id: apagarUnidade
        objectName: "apagarUnidade"
        property string sigla: ""
        property int pecas: 0
        property string substituta: ""
        readonly property var outras: escolher.lista.filter(u => u.sigla !== apagarUnidade.sigla)
        titulo: "Apagar a unidade " + sigla
        width: Math.min(560, Tema.largura - 24)
        function abrirCom(s, n) {
            sigla = s
            pecas = n
            substituta = ""
            open()
        }
        contentItem: ColumnLayout {
            spacing: 14
            Nota {
                Layout.fillWidth: true
                font.pixelSize: 15
                text: apagarUnidade.pecas === 0
                      ? "Nenhuma peça usa a unidade " + apagarUnidade.sigla + ". Ela sai da lista de unidades."
                      : (apagarUnidade.pecas === 1 ? "1 peça usa" : apagarUnidade.pecas + " peças usam")
                        + " a unidade " + apagarUnidade.sigla + ". Escolha a unidade que fica no lugar dela: "
                        + (apagarUnidade.pecas === 1 ? "a peça passa" : "as peças passam")
                        + " para a unidade escolhida, e a unidade " + apagarUnidade.sigla + " sai da lista."
            }
            Flickable {
                ArrastoLista { id: arrastoLista1 }
                id: rolagemTroca
                objectName: "substitutas"
                visible: apagarUnidade.pecas > 0
                Layout.fillWidth: true
                Layout.preferredHeight: Math.min(gradeTroca.implicitHeight, Tema.altura * 0.4)
                contentHeight: gradeTroca.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                GridLayout {
                    id: gradeTroca
                    width: rolagemTroca.width
                    columns: escolher.colunas
                    columnSpacing: 6
                    rowSpacing: 6
                    Repeater {
                        model: apagarUnidade.outras
                        delegate: AbstractButton {
                            PointHandler { onGrabChanged: (t, p) => arrastoLista1.observar(t, p) }
                            id: cartaoTroca
                            required property var modelData
                            readonly property bool ativa: modelData.sigla === apagarUnidade.substituta
                            objectName: "substituta_" + modelData.sigla
                            Layout.fillWidth: true
                            implicitHeight: Math.max(Tema.toqueMinimo, 44)
                            focusPolicy: Qt.StrongFocus
                            hoverEnabled: true
                            Accessible.role: Accessible.Button
                            Accessible.name: modelData.sigla + ", " + modelData.descricao
                            background: Rectangle {
                                radius: Tema.raioCampo
                                color: cartaoTroca.ativa ? Tema.atual
                                     : cartaoTroca.down ? Tema.botaoBaixo
                                     : cartaoTroca.hovered ? Tema.botaoSobre : Tema.cartaoEscolha
                                border.width: cartaoTroca.visualFocus ? 2 : 0
                                border.color: Tema.azulEscuro
                            }
                            contentItem: Text {
                                text: cartaoTroca.modelData.sigla
                                textFormat: Text.PlainText
                                horizontalAlignment: Text.AlignHCenter
                                verticalAlignment: Text.AlignVCenter
                                color: cartaoTroca.ativa ? Tema.tintaAtual : Tema.tinta
                                font.family: Tema.texto
                                font.pixelSize: 16
                                font.bold: true
                            }
                            onClicked: apagarUnidade.substituta = modelData.sigla
                            Keys.onReturnPressed: clicked()
                            Keys.onEnterPressed: clicked()
                        }
                    }
                }
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao {
                    objectName: "confirmarApagarUnidade"
                    tipo: "perigo"
                    icone: "lixeira"
                    text: "Apagar"
                    enabled: apagarUnidade.pecas === 0 || apagarUnidade.substituta !== ""
                    onClicked: escolher.apagar(apagarUnidade.sigla, apagarUnidade.substituta)
                }
            }
        }
    }

    contentItem: ColumnLayout {
        id: coluna
        spacing: 14
        // A janelinha cabe na tela (no celular, em pé, a tela é baixa): a lista
        // das unidades fica com a altura que sobra e rola; o resto (título,
        // nova unidade, "Criar e usar") aparece sempre inteiro.
        // 016 T063: o título saiu do conteúdo (está no topo do Painel, já contado no topPadding); restam 6 itens e
        // 5 espaços entre eles.
        readonly property real alturaDoResto: notaUnidade.implicitHeight
            + rotuloNova.implicitHeight + camposNova.implicitHeight + fracionada.implicitHeight
            + acoesNova.implicitHeight + 5 * spacing + escolher.topPadding + escolher.bottomPadding
        Nota {
            id: notaUnidade
            text: "As que vendem quebrado (como 0,350 kg ou 1,5 m) estão marcadas com “quebrado”."
            font.pixelSize: 14
            Layout.fillWidth: true
        }
        Flickable {
            ArrastoLista { id: arrastoLista2 }
            id: rolagem
            objectName: "unidadesGrupos"
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(grupos.implicitHeight, Tema.altura * 0.42,
                                             Math.max(110, Tema.altura - coluna.alturaDoResto - 24))
            contentHeight: grupos.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Column {
                id: grupos
                width: rolagem.width
                spacing: 10
                Repeater {
                    model: [escolher.linha1, escolher.linha2, escolher.demais]
                    delegate: GridLayout {
                        id: grade
                        required property var modelData
                        required property int index
                        objectName: "unidadesGrupo" + (index + 1)
                        visible: modelData.length > 0
                        columns: escolher.colunas
                        columnSpacing: 6
                        rowSpacing: 6
                        Repeater {
                            model: grade.modelData
                            delegate: AbstractButton {
                                PointHandler { onGrabChanged: (t, p) => arrastoLista2.observar(t, p) }
                                id: botaoUnidade
                                required property var modelData
                                readonly property bool ativa: modelData.sigla === escolher.atual
                                objectName: "unidade_" + modelData.sigla
                                Layout.preferredWidth: escolher.larguraBotao
                                Layout.fillHeight: true
                                padding: 6
                                implicitHeight: Math.max(Tema.toqueMinimo, 52, implicitContentHeight + topPadding + bottomPadding)
                                focusPolicy: Qt.StrongFocus
                                hoverEnabled: true
                                Accessible.role: Accessible.Button
                                Accessible.name: modelData.sigla + ", " + modelData.descricao
                                                 + (modelData.fracionada ? ", vende quebrado" : "")
                                background: Rectangle {
                                    radius: Tema.raioCampo
                                    color: botaoUnidade.ativa ? Tema.atual
                                         : botaoUnidade.down ? Tema.botaoBaixo
                                         : botaoUnidade.hovered ? Tema.botaoSobre : Tema.cartaoEscolha
                                    // 016 T073: sem contorno; só o foco do teclado desenha a borda.
                                    border.width: botaoUnidade.visualFocus ? 2 : 0
                                    border.color: Tema.azulEscuro
                                }
                                // A descrição inteira, sem cortar: quebra em quantas linhas precisar.
                                contentItem: Column {
                                    spacing: 1
                                    Text {
                                        width: parent.width
                                        // 016 T074 C5: a sigla longa (MWMWMW) não passa por baixo da lixeira;
                                        // margem igual dos dois lados para continuar centrada.
                                        leftPadding: lixeira.visible ? 22 : 0
                                        rightPadding: lixeira.visible ? 22 : 0
                                        text: botaoUnidade.modelData.sigla
                                        textFormat: Text.PlainText
                                        horizontalAlignment: Text.AlignHCenter
                                        wrapMode: Text.WrapAnywhere
                                        color: botaoUnidade.ativa ? Tema.tintaAtual : Tema.tinta
                                        font.family: Tema.texto
                                        font.pixelSize: 16
                                        font.bold: true
                                    }
                                    Text {
                                        width: parent.width
                                        text: botaoUnidade.modelData.descricao
                                        textFormat: Text.PlainText
                                        horizontalAlignment: Text.AlignHCenter
                                        wrapMode: Text.Wrap
                                        color: botaoUnidade.ativa ? Tema.tintaAtual : Tema.tinta
                                        font.family: Tema.texto
                                        font.pixelSize: 13
                                    }
                                    Text {
                                        width: parent.width
                                        visible: botaoUnidade.modelData.fracionada
                                        text: "quebrado"
                                        horizontalAlignment: Text.AlignHCenter
                                        color: botaoUnidade.ativa ? Tema.tintaAtual : Tema.tintaSuave
                                        font.family: Tema.texto
                                        font.pixelSize: 12
                                        font.italic: true
                                    }
                                }
                                onClicked: {
                                    escolher.escolhida(modelData.sigla)
                                    escolher.close()
                                }
                                Keys.onReturnPressed: clicked()
                                Keys.onEnterPressed: clicked()
                                // 016 T074: a lixeira no canto do cartão (a UN fica: o núcleo não a apaga).
                                // Delete com o cartão em foco faz o mesmo.
                                Keys.onDeletePressed: if (lixeira.visible) escolher.pedirApagar(modelData.sigla)
                                AbstractButton {
                                    id: lixeira
                                    objectName: "apagarUnidade_" + botaoUnidade.modelData.sigla
                                    visible: botaoUnidade.modelData.sigla !== "UN"
                                    anchors.top: parent.top
                                    anchors.right: parent.right
                                    width: 28
                                    height: 28
                                    // 016 T074 C5: meio escondida pela rolagem, a lixeira fica desligada (o ícone
                                    // some e um clique na parte à vista não pode apagar às cegas).
                                    readonly property real topoNaLista: grade.y + botaoUnidade.y + y
                                    readonly property bool inteiraAVista: topoNaLista >= rolagem.contentY
                                        && topoNaLista + height <= rolagem.contentY + rolagem.height
                                    // Fora da ordem do Tab (o cartão já recebe o foco): a dica ensina o Delete.
                                    // O texto fixo fica no ToolTip.text (H10: dica com dado precisaria de formato
                                    // declarado); a propriedade só o repete para a leitura de tela e os testes.
                                    readonly property string dica: ToolTip.text
                                    enabled: inteiraAVista
                                    focusPolicy: Qt.NoFocus
                                    hoverEnabled: true
                                    Accessible.role: Accessible.Button
                                    Accessible.name: "Apagar a unidade " + botaoUnidade.modelData.sigla
                                    Accessible.description: dica
                                    ToolTip.visible: hovered
                                    ToolTip.text: "Apagar a unidade (tecla Delete no cartão)"
                                    background: Rectangle {
                                        radius: Tema.raioCampo
                                        color: lixeira.down ? Tema.botaoBaixo : lixeira.hovered ? Tema.botaoSobre : "transparent"
                                    }
                                    contentItem: Item {
                                        Icone {
                                            // No desenho por software (computador sem placa de vídeo) o Shape do
                                            // ícone não respeita o corte da rolagem e vazava por cima de "Nova
                                            // unidade" (016 T074, foto t074-confirma-zz): só aparece inteiro à vista.
                                            objectName: "iconeLixeira_" + botaoUnidade.modelData.sigla
                                            visible: lixeira.inteiraAVista
                                            anchors.centerIn: parent
                                            nome: "lixeira"
                                            tamanho: 16
                                            cor: botaoUnidade.ativa ? Tema.tintaAtual : Tema.tintaSuave
                                        }
                                    }
                                    onClicked: escolher.pedirApagar(botaoUnidade.modelData.sigla)
                                }
                            }
                        }
                    }
                }
            }
        }
        Rotulo { id: rotuloNova; text: "Nova unidade"; Layout.topMargin: 4 }
        Linha {
            id: camposNova
            spacing: 10
            Layout.fillWidth: true
            Campo {
                id: sigla_
                rotulo: "Sigla"
                dica: "Ex.: QD"
                maximo: 6
                maiusculas: true
                Layout.preferredWidth: 110
                onConfirmado: descricao.focarSempre()
            }
            Campo {
                id: descricao
                rotulo: "Nome"
                dica: "Ex.: Quadrado de 10x10"
                maximo: 40
                Layout.fillWidth: true
                onConfirmado: escolher.criar()
            }
        }
        Marcar {
            id: fracionada
            text: "Vende quebrado (com vírgula)"
        }
        RowLayout {
            id: acoesNova
            Layout.alignment: Qt.AlignRight
            spacing: 10
            Botao { objectName: "criarUnidade"; text: "Criar e usar"; icone: "mais"; onClicked: escolher.criar() }
        }
    }
}
