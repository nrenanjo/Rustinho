import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Lista das unidades de medida para escolher (e criar uma nova).
// Ordem (Seção 6 do padrão, 0.9.18; a regra fica no núcleo, unidades.rs):
// 1ª linha = as 5 com mais peças ativas; 2ª linha = 6º ao 10º do cadastro e,
// entrando pela direita, as até 5 mais vendidas nas últimas 24 horas (T = a
// abertura da pílula Peças); depois, todas as outras pela sigla. Até 5
// botões por linha no computador e 3 no celular ou na janela estreita: cada
// grupo começa numa linha nova (menos na janela estreita) e a sequência não
// muda.
Painel {
    id: escolher
    titulo: "Unidade"
    // Na menor janela o lugar é dos cartões: cada um já diz se vende quebrado.
    subtitulo: noVao && Tema.fino && Tema.baixo ? "" : "As que vendem quebrado (como 0,350 kg ou 1,5 m) estão marcadas com “quebrado”."
    // No vão, a unidade nova fica no pé da tela, com o "Criar e usar" à direita, e os cartões com tudo o que sobra (dono,
    // 30/12/2026).
    height: noVao ? alturaMaxima : Math.min(implicitHeight, alturaMaxima)
    // O pé inteiro e uma fileira de cartões.
    conteudoMinimo: pe.implicitHeight + coluna.spacing + 64
    property var lista: []
    property string atual: ""
    // T da janela de 24 horas (RFC 3339). Vazio: o núcleo usa agora.
    property string referencia: ""
    // FALHA-04: chave da unidade nova (nova a cada vez que a janela abre).
    property string chave: ""
    signal escolhida(string sigla)
    property var rascunho: null
    readonly property var campos: visible && (sigla_.texto || descricao.texto || fracionada.checked)
        ? {qual: "unidade", sigla: sigla_.texto, descricao: descricao.texto, fracionada: fracionada.checked, chave: chave} : null
    onCamposChanged: if (visible && rascunho) rascunho.mudouJanelinha()
    voltarUmPasso: () => !!rascunho && rascunho.sairDaJanelinha(escolher)
    function repor(campos) {
        sigla_.texto = campos?.sigla || ""
        descricao.texto = campos?.descricao || ""
        fracionada.checked = !!campos?.fracionada
    }
    // No vão, a linha do pé pede mais largura, sem chegar embaixo da seta.
    width: Math.max(Math.min(Tema.medida.janelinhaLista, Tema.largura - 24), noVao ? Math.min(1000, folhaDoVao.width - 2 * ladoDaSeta) : 0)
    // Na janela estreita, com 5 a sigla partia ao meio ("P" e "C", uma embaixo da outra).
    readonly property int colunas: Tema.celular || width < 480 ? 3 : 5
    readonly property real larguraBotao: Math.floor((grupos.width - 6 * (colunas - 1)) / colunas)
    // As duas primeiras fileiras são de cinco. Na janela estreita, em três colunas, cada uma deixava um buraco: vai tudo
    // junto, na mesma ordem.
    readonly property bool tudoJunto: colunas < 5 && !Tema.celular
    readonly property var linha1: tudoJunto ? daLinha(1).concat(daLinha(2), daLinha(0)) : daLinha(1)
    readonly property var linha2: tudoJunto ? [] : daLinha(2)
    readonly property var demais: tudoJunto ? [] : daLinha(0)

    function daLinha(n) {
        return lista.filter(u => (u.linha === 1 || u.linha === 2 ? u.linha : 0) === n)
    }

    function abrirCom(sigla, instante, anterior) {
        if (anterior) repor(anterior)
        chave = anterior?.chave || Api.novaChave()
        atual = sigla
        referencia = instante || ""
        carregar()
        // A unidade nova que a pessoa começou a escrever e não criou continua ali (nada se perde).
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
        ServicosDaTela.chamarGerente("unidade_salvar", { sigla: sigla_.texto, descricao: descricao.texto, fracionada: fracionada.checked }, r => {
            if (!r.ok) {
                if (r.campo === "gerente")
                    ServicosDaTela.avisar(r.erro, "erro")
                else
                    (r.campo === "descricao" ? descricao : sigla_).erro = r.erro
                return
            }
            lista = r.dados.lista
            sigla_.texto = ""
            descricao.texto = ""
            fracionada.checked = false
            escolher.escolhida(r.dados.sigla)
            close()
        }, chave)
    }
    // 016 T074 (D-T074, D-T074b): a lixeira do cartão abre a confirmação. Se alguma peça usa a unidade, a
    // confirmação pede a que fica no lugar; apagar pede a senha do gerente (o núcleo confere tudo de novo).
    function pedirApagar(sigla) {
        const r = Api.chamar("unidade_uso", { sigla: sigla })
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        apagarUnidade.abrirCom(sigla, r.dados.pecas)
    }
    function apagar(sigla, substituta) {
        ServicosDaTela.chamarGerente("unidade_apagar", { sigla: sigla, substituta: substituta }, r => {
            if (!r.ok) {
                // Revisão 35, achado 3: o núcleo viu peças que a tela não viu (outro caixa mudou a unidade de uma
                // peça depois que a confirmação abriu). Relê o uso: a confirmação passa a pedir a que fica no lugar.
                if (r.campo === "substituta") {
                    const uso = Api.chamar("unidade_uso", { sigla: sigla })
                    if (uso.ok)
                        apagarUnidade.pecas = uso.dados.pecas
                }
                ServicosDaTela.avisar(r.erro, "erro")
                return
            }
            apagarUnidade.close()
            lista = r.dados.lista
            const n = r.dados.pecas
            // Revisão 35, achado 4: a peça aberta usava a unidade apagada. Ela passa para a que ficou no lugar ou,
            // sem nenhuma peça salva na unidade, para a UN (que nunca é apagada); antes, a ficha guardava a sigla
            // apagada e o salvar a criava de novo.
            const aberta = escolher.atual === sigla ? (r.dados.substituta || "UN") : ""
            ServicosDaTela.avisar("Unidade " + sigla + " apagada."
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
        function abrirCom(s, n) {
            sigla = s
            pecas = n
            substituta = ""
            open()
        }
        contentItem: ColumnLayout {
            spacing: 18
            MioloDaJanelinha {
                id: mioloDaTroca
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
                GridLayout {
                    objectName: "substitutas"
                    visible: apagarUnidade.pecas > 0
                    Layout.fillWidth: true
                    Layout.bottomMargin: Tema.alturaSombraCartao
                    columns: escolher.colunas
                    columnSpacing: 6
                    rowSpacing: Tema.alturaSombraCartao + 3
                    Repeater {
                        model: apagarUnidade.outras
                        delegate: AbstractButton {
                            PointHandler { onGrabChanged: (t, p) => mioloDaTroca.observar(t, p) }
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
                            checkable: true
                            checked: ativa
                            onCheckedChanged: {
                                if (checked !== ativa)
                                    checked = Qt.binding(() => cartaoTroca.ativa)
                            }
                            background: SuperficieCartao {
                                radius: Tema.raioCampo
                                deEscolha: true
                                color: cartaoTroca.ativa
                                     ? (cartaoTroca.down ? Tema.atualBaixo : cartaoTroca.hovered ? Tema.atualSobre : Tema.atual)
                                     : cartaoTroca.down || cartaoTroca.hovered ? Tema.cartaoEscolhaSobre : Tema.cartaoEscolha
                                focoDoCartao: cartaoTroca.visualFocus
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
                            onClicked: {
                                const topo = cartaoTroca.mapToItem(mioloDaTroca, 0, 0).y
                                if (topo < 0 || topo + height > mioloDaTroca.height) {
                                    mioloDaTroca.andar(topo < 0 ? topo : topo + height - mioloDaTroca.height)
                                    return
                                }
                                apagarUnidade.substituta = modelData.sigla
                            }
                            Keys.onReturnPressed: e => { if (!e.isAutoRepeat) clicked() }
                            Keys.onEnterPressed: e => { if (!e.isAutoRepeat) clicked() }
                        }
                    }
                }
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao {
                    objectName: "confirmarApagarUnidade"
                    tipo: "perigoSuave"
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
        // Só os cartões rolam; o pé fica sempre inteiro à vista.
        Flickable {
            ArrastoLista { id: arrastoLista2 }
            id: rolagem
            objectName: "unidadesGrupos"
            Layout.fillWidth: true
            // Entra na folga da janelinha: a sombra dos cartões não é cortada.
            readonly property real beirada: Tema.estreito ? 14 : 24
            Layout.leftMargin: -beirada
            Layout.rightMargin: -beirada
            readonly property real alturaSemTopo: grupos.implicitHeight + Tema.alturaSombraCartao
            Layout.fillHeight: true
            implicitHeight: alturaSemTopo
            contentHeight: grupos.y + alturaSemTopo
            clip: alturaSemTopo > height + 0.5
            boundsBehavior: Flickable.StopAtBounds
            SeguirFoco { id: focoUnidade; rolagem: rolagem }
            Column {
                id: grupos
                x: rolagem.beirada
                y: rolagem.clip ? Tema.sombraEscolha.desfoque - Tema.sombraEscolha.desce : 0
                width: rolagem.width - 2 * rolagem.beirada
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
                        rowSpacing: Tema.alturaSombraCartao + 3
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
                                // Altura par mantém as duas metades da sombra iguais. Arredondar para cima
                                // para não tirar espaço da descrição quando a fonte pede mais uma linha.
                                implicitHeight: 2 * Math.ceil(Math.max(Tema.toqueMinimo, 52,
                                                                     implicitContentHeight + topPadding + bottomPadding) / 2)
                                focusPolicy: Qt.StrongFocus
                                hoverEnabled: true
                                Accessible.role: Accessible.Button
                                Accessible.name: modelData.sigla + ", " + modelData.descricao
                                                 + (modelData.fracionada ? ", vende quebrado" : "")
                                checkable: true
                                checked: ativa
                                onCheckedChanged: {
                                    if (checked !== ativa)
                                        checked = Qt.binding(() => botaoUnidade.ativa)
                                }
                                background: SuperficieCartao {
                                    radius: Tema.raioCampo
                                    deEscolha: true
                                    color: botaoUnidade.ativa
                                         ? (botaoUnidade.down ? Tema.atualBaixo : botaoUnidade.hovered ? Tema.atualSobre : Tema.atual)
                                         : botaoUnidade.down || botaoUnidade.hovered ? Tema.cartaoEscolhaSobre : Tema.cartaoEscolha

                                    focoDoCartao: botaoUnidade.visualFocus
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
                                        color: botaoUnidade.ativa ? Tema.tintaAtual : Tema.tinta
                                        font.family: Tema.texto
                                        font.pixelSize: 12
                                        font.italic: true
                                    }
                                }
                                // O teclado não escolhe a unidade que não aparece inteira: o primeiro toque só a
                                // mostra. O clique é na parte à vista, e escolhe.
                                function mostrarSeCortada() {
                                    const yLista = botaoUnidade.mapToItem(rolagem, 0, 0).y
                                    if (yLista >= 0 && yLista + height <= rolagem.height)
                                        return false
                                    focoUnidade.conferir()
                                    return true
                                }
                                onClicked: {
                                    const usar = () => escolher.escolhida(modelData.sigla)
                                    if (escolher.rascunho && escolher.rascunho.sairDaJanelinha(escolher, usar)) return
                                    usar()
                                    escolher.close()
                                }
                                Keys.onReturnPressed: e => { if (!e.isAutoRepeat && !mostrarSeCortada()) clicked() }
                                Keys.onEnterPressed: e => { if (!e.isAutoRepeat && !mostrarSeCortada()) clicked() }
                                Keys.onSpacePressed: e => { e.accepted = e.isAutoRepeat || mostrarSeCortada() }
                                // O botão escolhe ao soltar o Espaço: não vale soltar o que só mostrou a unidade.
                                Keys.onReleased: e => { e.accepted = e.key === Qt.Key_Space && (e.isAutoRepeat || !down) }
                                // 016 T074: a lixeira no canto do cartão (a UN fica: o núcleo não a apaga).
                                // Delete com o cartão em foco faz o mesmo.
                                Keys.onDeletePressed: if (lixeira.visible && lixeira.enabled) escolher.pedirApagar(modelData.sigla)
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
                                    readonly property real topoNaLista: grupos.y + grade.y + botaoUnidade.y + y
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
                                        color: !lixeira.down && !lixeira.hovered ? "transparent"
                                             : botaoUnidade.ativa ? (lixeira.down ? Tema.botaoBaixo : Tema.botaoSobre)
                                             : Qt.alpha(Tema.selo.perigo.texto, lixeira.down ? 0.25 : 0.20)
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
                                            cor: botaoUnidade.ativa && !lixeira.hovered && !lixeira.down
                                                 ? Tema.tintaAtual : Tema.tintaSuave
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
        GridLayout {
            id: pe
            objectName: "peDaUnidade"
            // Numa linha só; na janela estreita, os campos em cima e o resto embaixo.
            readonly property bool umaLinha: escolher.width >= 640
            // As caixas, a marca e o botão na mesma altura, também com o erro embaixo de um campo.
            readonly property real descida: umaLinha ? sigla_.entrada.y : 0
            columns: umaLinha ? 4 : 2
            columnSpacing: umaLinha ? 14 : 10
            rowSpacing: 10
            Layout.fillWidth: true
            Campo {
                id: sigla_
                rotulo: "Sigla"
                dica: "Ex.: QD"
                maximo: 6
                maiusculas: true
                Layout.preferredWidth: 110
                Layout.fillWidth: false
                Layout.alignment: Qt.AlignTop
                onConfirmado: descricao.focarSempre()
            }
            Campo {
                id: descricao
                corretor: "unidade_salvar"
                valorEnviado: d => d.descricao
                rotulo: "Nome da unidade nova"
                dica: "Ex.: Quadrado de 10x10"
                maximo: 40
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                onConfirmado: escolher.criar()
            }
            Marcar {
                id: fracionada
                text: "Vende quebrado"
                Layout.columnSpan: 1
                Layout.topMargin: pe.descida + (pe.umaLinha ? (sigla_.altura - implicitHeight) / 2 : 0)
                Layout.alignment: Qt.AlignTop
            }
            Botao {
                objectName: "criarUnidade"
                text: "Criar e usar"
                icone: "mais"
                Layout.topMargin: pe.descida + (pe.umaLinha ? (sigla_.altura - implicitHeight) / 2 : 0)
                Layout.alignment: Qt.AlignTop | Qt.AlignRight
                onClicked: escolher.criar()
            }
        }
    }
}
