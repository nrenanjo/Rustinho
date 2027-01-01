import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

ColumnLayout {
    id: aba
    spacing: Tema.medida.entreCartoes
    objectName: "abaComissao"
    property var dados: null
    property var pessoas: []
    readonly property var daLoja: ServicosDaTela.estado
    readonly property string minhaId: daLoja.usuario?.id || ""
    property var itemEscolhido: null
    property int pagina: 0
    readonly property int tamanho: dados && dados.porPagina ? dados.porPagina : 8
    readonly property int totalItens: dados && dados.totalItens !== undefined ? dados.totalItens : itens.length
    readonly property var itens: dados ? dados.itens || [] : []
    readonly property var fechamentos: dados ? dados.fechamentos || [] : []

    // O que a pessoa digitou e ainda não salvou.
    readonly property bool taxaMudou: !!dados && taxa.texto !== dados.percentual
    readonly property bool excecaoMudou: !!itemEscolhido && excecao.texto !== itemEscolhido.percentual
    readonly property bool mudou: taxaMudou || excecaoMudou
    readonly property var campos: [taxa, excecao]
    function descartar() {
        if (dados)
            taxa.texto = dados.percentual
        if (itemEscolhido)
            excecao.texto = itemEscolhido.percentual
        taxa.erro = excecao.erro = ""
    }
    // Trocar de pessoa ou de peça tira o campo da tela: antes, a pessoa salva ou diz que não quer.
    function semPerder(campoMudou, nome, seguir) {
        if (!campoMudou)
            return seguir()
        ServicosDaTela.avisar("A taxa de " + nome + " ainda não foi salva.", "acao", {botao: "Trocar sem salvar", acao: seguir})
    }
    // O F2, o Enter e o "Salvar" do alto: a taxa e a exceção, uma de cada vez. Para na que for recusada.
    function gravar(depois) {
        const faltam = [taxaMudou ? false : null, excecaoMudou ? true : null].filter(v => v !== null)
        const seguir = i => i === faltam.length ? depois(true) : salvar(faltam[i], (ok, desistiu, erro) => ok ? seguir(i + 1) : depois(false, desistiu, erro))
        seguir(0)
    }

    function abrirItem(id) {
        const r = Api.chamar("produto_abrir", {id:id})
        itemEscolhido = r.ok ? {id:id, nome:r.dados.nome, percentual:r.dados.comissao || ""} : null
        excecao.texto = itemEscolhido ? itemEscolhido.percentual : ""
        excecao.erro = ""
        if (!r.ok)
            ServicosDaTela.avisar(r.erro, "erro")
    }

    // `depois(salvou, desistiu, erro)` (opcional): sem ele, o erro é dito aqui.
    function salvar(item, depois) {
        const d = item ? {produtoId:itemEscolhido.id, percentual:excecao.texto, anterior:itemEscolhido.percentual}
                       : {usuarioId:dados.usuarioId, percentual:taxa.texto, anterior:taxa.anterior}
        ServicosDaTela.chamarGerente("config_comissao_salvar", d, r => {
            if (!r.ok) {
                const desistiu = r.campo === "gerente" || r.campo === "precos"
                if (!depois)
                    ServicosDaTela.avisar(r.erro, "erro")
                if (r.campo === "anterior") {
                    if (item) abrirItem(d.produtoId)
                    else consultar(d.usuarioId, pagina, true)
                    if (item ? itemEscolhido?.id !== d.produtoId : dados?.usuarioId !== d.usuarioId) {
                        if (depois) depois(false, false, r.erro)
                        return
                    }
                    const campo = item ? excecao : taxa
                    const atual = campo.texto
                    campo.texto = d.percentual
                    campo.erro = atual ? "Agora está em " + Tema.pct(atual) + "%. Confira antes de salvar."
                                       : "Agora está sem percentual. Confira antes de salvar."
                }
                if (depois) depois(false, desistiu, r.erro)
                return
            }
            if (item)
                abrirItem(d.produtoId)
            else
                consultar(d.usuarioId, pagina, true)
            ServicosDaTela.avisar("Percentual salvo.", "ok")
            if (depois) depois(true)
        })
    }

    function consultar(id, numero, depoisDeSalvar) {
        if (id && id !== minhaId && !ServicosDaTela.podeGerente("comissao_outros", true)) {
            voltarParaMim()
            return
        }
        const r = Api.chamar("config_comissao_ler", { usuarioId: id || "", de: inicio.texto, ate: fim.texto, pagina: numero || 0, listaContinua: true })
        if (!r.ok) {
            dados = null
            if ((r.campo !== "de" && r.campo !== "ate") || taxa.usuario !== (id || minhaId))
                taxa.usuario = taxa.texto = taxa.anterior = taxa.erro = ""
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        // Mudar o período ou a página não troca a taxa em edição nem o valor que o núcleo vai conferir.
        if (depoisDeSalvar || taxa.usuario !== r.dados.usuarioId || taxa.texto === (dados ? dados.percentual : taxa.anterior)) {
            taxa.usuario = r.dados.usuarioId
            taxa.anterior = taxa.texto = r.dados.percentual
            taxa.erro = ""
        }
        dados = r.dados
        pagina = numero || 0
        inicio.texto = dados.de
        fim.texto = dados.ate
    }

    function voltarParaMim() {
        pessoa.limparEscolha()
        pessoas = []
        Api.chamar("gerente_encerrar", { acoes: ["comissao_outros"], soConsultas: true })
        if (!dados || dados.usuarioId !== minhaId) {
            inicio.texto = fim.texto = ""
            consultar("")
        }
    }

    function conferirPessoa() {
        if ((pessoas.length || (dados && dados.usuarioId !== minhaId))
                && !ServicosDaTela.podeGerente("comissao_outros", true, true))
            voltarParaMim()
    }

    ConferirConsulta {
        proteger: [pessoa.janelaDeEscolha]
        running: aba.pessoas.length > 0 || (!!aba.dados && aba.dados.usuarioId !== aba.minhaId)
        onConferir: aba.conferirPessoa()
    }

    function escolherPessoa() {
        ServicosDaTela.comGerente("comissao_outros", () => {
            const r = Api.chamar("usuarios_listar")
            if (!r.ok) {
                ServicosDaTela.avisar(r.erro, "erro")
                return
            }
            pessoas = r.dados.map(u => ({ id: u.id, nome: u.nomeNaLista || u.nome }))
            pessoa.indice = pessoas.findIndex(u => u.id === minhaId)
            pessoa.abrirEscolha()
        })
    }

    ColunasConfig {
        Faixa {
            id: resumo
            objectName: "resumoComissao"
            Layout.alignment: Qt.AlignTop
            Layout.preferredWidth: 1
            titulo: "Comissão do período"
            subtitulo: aba.dados ? aba.dados.de + " a " + aba.dados.ate : ""
            Layout.fillWidth: true
            Linha {
                Layout.fillWidth: true
                Campo { id: inicio; rotulo: "De"; maximo: 10; Layout.fillWidth: true }
                Campo { id: fim; rotulo: "Até"; maximo: 10; Layout.fillWidth: true }
                Botao {
                    text: "Consultar"
                    tipo: "secundario"
                    Layout.alignment: Qt.AlignBottom
                    onClicked: aba.consultar(aba.pessoas[pessoa.indice] ? aba.pessoas[pessoa.indice].id : "")
                }
            }
            Linha {
                Layout.fillWidth: true
                Botao {
                    objectName: "comissaoOutros"
                    text: pessoa.visible ? "Voltar à minha" : "Ver outra pessoa"
                    tipo: "secundario"
                    Layout.alignment: Qt.AlignBottom
                    onClicked: aba.semPerder(aba.taxaMudou, aba.dados?.nome, () => pessoa.visible ? aba.voltarParaMim() : aba.escolherPessoa())
                }
            }
            Selecao {
                id: pessoa
                objectName: "comissaoPessoa"
                rotulo: "Ver comissão de"
                visible: aba.pessoas.length > 0
                Layout.fillWidth: true
                modelo: aba.pessoas.map(u => u.nome)
                onEscolhido: {
                    const u = aba.pessoas[indice]
                    if (!u) return
                    const atual = aba.pessoas.findIndex(p => p.id === aba.dados?.usuarioId)
                    if (aba.taxaMudou && indice !== atual) {
                        const pedida = indice
                        pessoa.indice = atual
                        aba.semPerder(true, aba.dados.nome, () => { pessoa.indice = pedida; aba.consultar(u.id) })
                    } else {
                        aba.consultar(u.id)
                    }
                }
            }
            Linha {
                visible: !!aba.dados
                Layout.fillWidth: true
                spacing: Tema.e3
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: Tema.e2
                    Rotulo {
                        Layout.fillWidth: true
                        text: aba.dados ? aba.dados.nome : ""
                        color: Tema.tintaNo(resumo.color)
                        font: Tema.letra.tituloCartao
                    }
                    Nota {
                        Layout.fillWidth: true
                        text: !aba.dados ? "" : aba.dados.percentual
                            ? "Percentual padrão de " + Tema.pct(aba.dados.percentual) + "%"
                            : "Sem percentual padrão"
                    }
                }
                Rotulo {
                    text: aba.dados ? "R$ " + Tema.valor(aba.dados.comissao) : ""
                    color: Tema.tintaNo(resumo.color)
                    font: Tema.letra.numero
                }
            }
            Nota {
                Layout.fillWidth: true
                text: !aba.dados ? "" : aba.dados.vendas + (aba.dados.vendas === 1 ? " venda" : " vendas")
                    + "  ·  R$ " + Tema.valor(aba.dados.vendido) + " em vendas"
                    + (aba.dados.saldoAnterior ? "  ·  Saldo anterior de R$ " + Tema.valor(aba.dados.saldoAnterior) : "")
            }
        }
        Faixa {
            titulo: "Percentuais de comissão"
            objectName: "percentuaisComissao"
            Layout.preferredWidth: 1
            Layout.alignment: Qt.AlignTop
            Nota {
                text: "Para salvar, confirme com a senha de um gerente."
                Layout.fillWidth: true
            }
            Layout.fillWidth: true
            Linha {
                Layout.fillWidth: true
                visible: !!aba.dados
                Campo {
                    id: taxa
                    property string usuario: ""
                    property string anterior: ""
                    objectName: "taxaVendedor"
                    rotulo: aba.dados ? "Taxa de " + aba.dados.nome : "Taxa do vendedor"
                    numerico: true
                    sensivel: true
                    grupoPrivado: "comissao"
                    sufixo: "%"
                    dica: "Sem percentual"
                    maximo: 6
                    onConfirmado: if (aba.taxaMudou) aba.salvar(false)
                    Layout.fillWidth: true
                }
                Botao {
                    objectName: "salvarTaxa"
                    text: "Salvar taxa"
                    enabled: aba.taxaMudou
                    Layout.alignment: Qt.AlignBottom
                    onClicked: aba.salvar(false)
                }
            }
            Botao {
                text: "Escolher peça ou serviço"
                tipo: "secundario"
                onClicked: busca.abrirCom("", "")
            }
            Linha {
                Layout.fillWidth: true
                visible: !!aba.itemEscolhido
                Campo {
                    id: excecao
                    objectName: "taxaItem"
                    rotulo: aba.itemEscolhido ? aba.itemEscolhido.nome : "Taxa do item"
                    numerico: true
                    sensivel: true
                    grupoPrivado: "comissao"
                    sufixo: "%"
                    dica: "Usar a taxa do vendedor"
                    maximo: 6
                    onConfirmado: if (aba.excecaoMudou) aba.salvar(true)
                    Layout.fillWidth: true
                }
                Botao {
                    objectName: "salvarExcecao"
                    text: "Salvar exceção"
                    enabled: aba.excecaoMudou
                    Layout.alignment: Qt.AlignBottom
                    onClicked: aba.salvar(true)
                }
            }
            Nota {
                Layout.fillWidth: true
                text: "Use de 0 a 100%. Deixe a exceção vazia para usar a taxa do vendedor. Com 0%, o item não paga comissão."
            }
        }
    }

    Faixa {
        titulo: "Vendas e acertos"
        objectName: "itensDaComissao"
        Layout.fillWidth: true
        visible: !!aba.dados
        Nota {
            visible: !aba.itens.length
            text: "Nenhuma venda ou acerto neste período."
            Layout.fillWidth: true
        }
        LinhasDaPagina {
            modelo: aba.itens
            spacing: 0
            Layout.fillWidth: true
            delegate: LinhaBase {
                id: linha
                required property var modelData
                required property int index
                ordemDaLinha: (parent?.primeira || 0) + index
                nomeDaLinha: modelData.descricao + ", " + Tema.valor(modelData.comissao)
                duasLinhas: true
                recebeTrave: false
                Layout.fillWidth: true
                Linha {
                    id: conteudo
                    Layout.fillWidth: true
                    ColumnLayout {
                        spacing: Tema.e1
                        Layout.fillWidth: true
                        Rotulo {
                            text: linha.modelData.tipo + "  ·  Nº " + linha.modelData.venda + "  ·  " + linha.modelData.data
                                + (linha.modelData.dataVenda && linha.modelData.dataVenda !== linha.modelData.data
                                   ? "  ·  Venda de " + linha.modelData.dataVenda : "")
                                + (linha.modelData.caixa ? "  ·  " + linha.modelData.caixa : "")
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }
                        Rotulo {
                            text: linha.modelData.descricao
                            color: Tema.tintaNo(palette.window)
                            font: Tema.letra.lista
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                        }
                    }
                    Nota {
                        text: "R$ " + Tema.valor(linha.modelData.base) + " × " + Tema.pct(linha.modelData.percentual) + "%"
                    }
                    Rotulo {
                        text: "R$ " + Tema.valor(linha.modelData.comissao)
                        font: Tema.letra.subtitulo
                        color: Tema.tintaNo(palette.window)
                    }
                }
            }
        }
        Botao {
            id: abrirHistorico
            property bool mostrar: false
            visible: aba.fechamentos.length > 0
            tipo: "secundario"
            text: mostrar ? "Ocultar fechamentos" : "Ver últimos fechamentos"
            onClicked: mostrar = !mostrar
        }
        Repeater {
            model: abrirHistorico.mostrar ? aba.fechamentos : []
            delegate: LinhaBase {
                id: fecho
                required property var modelData
                required property int index
                ordemDaLinha: index
                nomeDaLinha: valorFecho.text
                recebeTrave: false
                Layout.fillWidth: true
                Nota {
                    id: valorFecho
                    Layout.fillWidth: true
                    text: fecho.modelData.de + " a " + fecho.modelData.ate + "  ·  R$ " + Tema.valor(fecho.modelData.valor)
                        + (fecho.modelData.cancelado ? "  ·  Reaberto" : "  ·  Fechado")
                }
            }
        }
    }

    Faixa {
        Layout.fillWidth: true
        titulo: "Como funciona"
        objectName: "regrasDaComissao"
        Nota {
            Layout.fillWidth: true
            text: "A comissão conta na venda, mesmo a prazo. O desconto da venda é dividido entre os itens. A taxa da peça ou do serviço vale primeiro, inclusive se for zero. Sem taxa no item, vale a da pessoa."
        }
        Nota {
            Layout.fillWidth: true
            text: "A venda guarda a taxa. Nas vendas antigas sem esse registro, vale a taxa atual do vendedor. O total é arredondado depois da soma. Os itens podem diferir por centavos."
        }
        Nota {
            Layout.fillWidth: true
            text: "Devoluções e cancelamentos descontam da comissão. Depois do fechamento, o acerto entra no período aberto. O Financeiro fecha até ontem. Saldo positivo gera uma conta a pagar. Saldo negativo passa ao período seguinte."
        }
    }

    EscolherPeca {
        id: busca
        paraComissao: true
        titulo: "Escolher peça ou serviço"
        onEscolhida: produtoId => aba.semPerder(aba.excecaoMudou, aba.itemEscolhido?.nome, () => aba.abrirItem(produtoId))
    }
    Component.onCompleted: consultar("")
}
