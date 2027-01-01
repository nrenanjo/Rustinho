import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Clientes ou fornecedores: busca única e lista.
FocusScope {
    id: tela
    // "cliente" ou "fornecedor"
    property string papel: "cliente"
    property string buscaInicial: ""
    // Nome desta tela no "voltar" de uma tela aberta pela navegação guiada.
    readonly property string nomeNaNavegacao: tela.fornecedores ? "Fornecedores" : "Clientes"
    property var itens: []
    property int total: 0
    property bool buscou: false
    readonly property bool fornecedores: papel === "fornecedor"
    // 024 T118: o "Continuar" dos Rascunhos volta à importação aberta aqui. O preenchimento mora na janelinha.
    property var rascunhoRecuperado: null
    property string trabalhoDesativadoId: ""
    property var buscasAnteriores: null
    BuscasDaTela {
        id: buscas
        nomeDaTela: tela.fornecedores ? "busca/TelaEstoque" : "busca/TelaPessoas"
        onBuscaReposta: tela.retomarLista()
    }
    StackView.onRemoved: buscas.sair()
    Component.onCompleted: {
        if (trabalhoDesativadoId === "") {
            buscas.iniciar(buscasAnteriores)
            buscas.mostrar(busca, fornecedores ? "fornecedores" : "clientes", "", !!buscaInicial, "", buscaInicial)
            inativos.checked = !buscaInicial && buscas.vistas.inativos === true
        }
    }
    readonly property bool rascunhoFalhou: !!importador.item && importador.item.rascunhoFalhou
    function guardarRascunhoAgora() { return !importador.item || importador.item.guardarAgora() }
    function temRascunhoSignificativo() { return !!importador.item && importador.item.temTrabalho }
    // A janelinha só é montada quando alguém a chama: a tela abre leve.
    function importacao() {
        importador.active = true
        return importador.item
    }

    function retomarLista() {
        inativos.checked = buscas.vistas.inativos === true
        buscar(true)
    }

    function lembrarLista() {
        if (!buscas.lida || buscas.voltando || !buscou)
            return
        buscas.vistas.inativos = inativos.checked
        buscas.vistas.pessoa = itens[lista.currentIndex]?.id || ""
        if (!(buscas.chave in buscas.textos))
            buscas.textos[buscas.chave] = busca.texto
        buscas.mudou()
    }

    function buscar(manterSelecao) {
        const r = Api.chamar("pessoas_buscar", { texto: busca.texto, papel: papel, inativos: inativos.checked, completa: true })
        if (r.ok) {
            total = r.dados.total
            if (manterSelecao && itens.length && !buscas.textoReposto) {
                lista.refazerNoLugar(() => itens = r.dados.itens)
            } else {
                const anterior = manterSelecao ? buscas.vistas.pessoa : ""
                itens = r.dados.itens
                const i = anterior ? itens.findIndex(p => p.id === anterior) : -1
                lista.currentIndex = i >= 0 ? i : itens.length && !buscas.textoReposto ? 0 : -1
                if (lista.currentIndex <= 0)
                    ServicosDaTela.rolarSuave(lista, lista.originY)
            }
        } else {
            itens = []
            total = 0
            ServicosDaTela.avisar(r.erro, "erro")
        }
        buscou = r.ok
    }

    function abrirPessoa(indice) {
        if (indice >= 0 && indice < itens.length)
            ServicosDaTela.abrir("TelaPessoa", { pessoaId: itens[indice].id, papel: papel })
    }

    function nova() {
        ServicosDaTela.abrir("TelaPessoa", { pessoaId: "", papel: papel, veioDaLista: true })
    }

    function cadastrarDaBusca() {
        ServicosDaTela.abrir("TelaPessoa", { pessoaId: "", papel: papel, veioDaLista: true, buscaInicial: busca.texto.trim() })
    }

    function focarBusca() {
        busca.focar()
    }

    // O Esc e a seta fazem o mesmo (D-V3, decidida pelo dono em 07/11/2026:
    // com a busca preenchida, os dois voltam direto). limparBuscaAntes só
    // limparia a busca antes se a regra mudasse em Main.
    function aoEsc(daSeta) {
        if (busca.texto !== "" && ServicosDaTela.limparBuscaAntes(daSeta)) {
            busca.texto = ""
            buscar()
        } else {
            ServicosDaTela.voltar()
        }
    }


    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active && !ServicosDaTela.temJanelinhaAberta
        onActivated: tela.nova()
    }

    Keys.onDownPressed: lista.andarNaLista(1)
    Keys.onUpPressed: lista.andarNaLista(-1)
    Keys.onPressed: e => {
        if (e.key === Qt.Key_PageDown || e.key === Qt.Key_PageUp) {
            lista.andarNaLista(e.key === Qt.Key_PageDown ? lista.linhasPorPagina : -lista.linhasPorPagina)
            e.accepted = true
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.medida.margem
        // 016 T011 (D20): sem margem embaixo; a folga fica depois do último item da lista.
        anchors.bottomMargin: 0
        anchors.topMargin: Tema.fino ? Tema.e3 : Tema.medida.topo
        spacing: Tema.medio ? Tema.e2 : Tema.e3

        Cabecalho {
            sensivel: true
            titulo: tela.fornecedores ? "Estoque / Fornecedores" : "Clientes"
            subtitulo: {
                const n = tela.total
                const nome = tela.fornecedores ? (n === 1 ? "fornecedor" : "fornecedores") : (n === 1 ? "cliente" : "clientes")
                // Com texto na busca, vale quantos ela achou.
                const achados = tela.itens.length
                return "Cadastro e contatos · " + (busca.texto.trim() ? achados + (achados === 1 ? " resultado" : " resultados") : n + " " + nome)
            }
            Layout.fillWidth: true
            Botao {
                text: "Importar XML"
                icone: "importar"
                tipo: "secundario"
                onClicked: tela.importacao().abrirCom()
            }
            Botao {
                text: tela.fornecedores ? "Novo fornecedor" : "Novo cliente"
                icone: "mais"
                atalho: "F2"
                onClicked: tela.nova()
            }
        }

        // Fornecedores faz parte da pílula unida "Estoque / Fornecedores".
        Pilulas {
            nome: "Estoque ou Fornecedores"
            visible: tela.fornecedores
            modelo: [{ id: "estoque", nome: "Estoque" }, { id: "fornecedores", nome: "Fornecedores" }]
            atual: "fornecedores"
            onEscolhido: id => {
                if (id === "estoque")
                    ServicosDaTela.substituir("TelaEstoque", buscas.passar())
            }
        }

        // Uma pílula só não gasta uma linha: fica ao lado da busca, e desce quando a janela é estreita.
        GridLayout {
            columns: Tema.estreito ? 1 : 2
            columnSpacing: Tema.e2
            rowSpacing: Tema.e2
            Layout.fillWidth: true
            BuscaDaLista {
                id: busca
                intervaloBusca: 160
                icone: "busca"
                dica: Tema.estreito ? "Buscar " + (tela.fornecedores ? "fornecedor" : "cliente")
                      : tela.fornecedores ? "Buscar por nome, fantasia, CNPJ, telefone ou cidade"
                                          : "Buscar por nome, CPF, CNPJ, telefone, cidade ou placa"
                Layout.fillWidth: true
                onPesquisar: tela.buscar()
                onAbrirResultado: tela.abrirPessoa(lista.currentIndex)
            }
            Botao {
                id: inativos
                text: "Mostrar inativos"
                pequeno: true
                Layout.alignment: Qt.AlignRight | Qt.AlignVCenter
                checkable: true
                tipo: checked ? "principal" : "secundario"
                onToggled: {
                    tela.buscar()
                    tela.lembrarLista()
                }
            }
        }

        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            SuperficieCartao {
                width: parent.width
                readonly property real topo: colunas.visible ? colunas.height : Tema.raioCartao
                readonly property real livre: parent.height - Tema.e3 - topo - Tema.raioCartao
                // Se a última linha e a folga cabem juntas, não role só pela folga.
                height: topo + Tema.raioCartao + (lista.contentHeight <= livre ? lista.contentHeight
                        : colunas.visible && livre >= Tema.medida.linhaDupla
                        ? Math.floor(livre / Tema.medida.linhaDupla) * Tema.medida.linhaDupla : Math.max(0, livre))
                visible: tela.itens.length > 0
                CabecalhoLista {
                    id: colunas
                    width: parent.width
                    visible: !Tema.estreito && width >= Tema.medida.janelinhaMaxima
                    // Na janela comum o código automático inteiro cabe; na menor, encurta no meio.
                    readonly property real codigo: Tema.medida.folgaLinha * (width >= 1200 ? 8 : 5)
                    colunasDaLista: [{titulo: "Código", largura: codigo},
                        {titulo: busca.texto.trim() === "" ? "Nome · alterados por último" : "Nome"},
                        {titulo: "CPF / CNPJ", largura: Tema.e5 * 10},
                        {titulo: "Telefone", largura: Tema.medida.botaoPequeno * 5},
                        {titulo: "Cidade", largura: Tema.e5 * 9}]
                }
                ListaBase {
                    id: lista
                    objectName: "listaDePessoas"
                    anchors.fill: parent
                    anchors.topMargin: parent.topo
                    anchors.bottomMargin: Tema.raioCartao
                    footer: FolgaDoFim { objectName: "fimDeListaDePessoas" }
                    model: tela.itens
                    linhasPorPagina: Math.max(1, Math.floor(height / Tema.medida.linhaDupla))
                    onCurrentIndexChanged: if (_andando) tela.lembrarLista()
                    delegate: LinhaPessoa {
                        required property var modelData
                        required property int index
                        item: modelData
                        indice: index
                        larguraDoCodigo: colunas.codigo
                        onAbrir: tela.abrirPessoa(index)
                    }
                }
            }

            Flickable {
                objectName: "areaVaziaDePessoas"
                visible: tela.buscou && !tela.itens.length
                anchors.fill: parent
                contentHeight: Math.max(height, vazio.implicitHeight + Tema.e4)
                boundsBehavior: Flickable.StopAtBounds
                clip: true
                ArrastoLista {}
                EstadoVazio {
                    id: vazio
                    objectName: "vazioDePessoas"
                    width: parent.width
                    height: parent.height
                    readonly property string termo: busca.texto.trim()
                    titulo: termo ? "Nada encontrado" : tela.fornecedores ? "Nenhum fornecedor ainda" : "Nenhum cliente ainda"
                    texto: termo ? "Ninguém combina com “" + termo + "”."
                          : tela.fornecedores ? "Os fornecedores também são cadastrados sozinhos quando você importa o XML de uma compra."
                          : "Cadastre quem compra a prazo, pede nota com CPF/CNPJ ou traz o carro para a oficina."
                    acao: termo ? "Cadastrar “" + termo + "”" : tela.fornecedores ? "Cadastrar fornecedor" : "Cadastrar o primeiro cliente"
                    iconeDaAcao: "mais"
                    onAcionado: termo ? tela.cadastrarDaBusca() : tela.nova()
                }
            }
        }
    }

    StackView.onActivated: {
        if (ServicosDaTela.retornandoDeF11)
            return
        buscar(true)
        if (rascunhoRecuperado) {
            const guardado = rascunhoRecuperado
            rascunhoRecuperado = null
            importacao().continuar(guardado, trabalhoDesativadoId)
            return
        }
        busca.focarCursor()
    }

    Loader {
        id: importador
        active: false
        sourceComponent: ImportarCadastros {
            origem: tela.fornecedores ? "fornecedores" : "clientes"
            onImportou: tela.buscar()
        }
    }
}
