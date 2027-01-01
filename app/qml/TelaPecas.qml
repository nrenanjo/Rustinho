import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Peças: busca única (código, nome, marca, carro...) e lista de resultados.
FocusScope {
    id: tela
    objectName: "telaPecas"
    // Nome desta tela no "voltar" de uma tela aberta pela navegação guiada.
    readonly property string nomeNaNavegacao: "Peças"
    // Unidades de medida (0.9.18): T da janela de 24 horas das vendas = a
    // abertura desta pílula (cada abertura empilha uma tela nova; enquanto
    // ela fica aberta, T não muda).
    readonly property string abertaEm: new Date().toISOString()
    property string buscaInicial: ""
    property var filtrosIniciais: null
    property var preferenciasDaVisita: null
    // 024 T118: o "Continuar" dos Rascunhos volta à importação aberta aqui. O preenchimento mora na janelinha.
    property var rascunhoRecuperado: null
    property string trabalhoDesativadoId: ""
    readonly property bool rascunhoFalhou: !!importador.item && importador.item.rascunhoFalhou
    function guardarRascunhoAgora() { return !importador.item || importador.item.guardarAgora() }
    function temRascunhoSignificativo() { return !!importador.item && importador.item.temTrabalho }
    // A janelinha só é montada quando alguém a chama: a tela abre leve.
    function importacao() {
        importador.active = true
        return importador.item
    }
    // N04 (dev.3.3, passo 7.5): a lista é contínua, sem páginas. As peças vêm do
    // núcleo em partes, na ordem da lista inteira, e a próxima parte vem sozinha
    // quando a rolagem (ou o teclado) chega perto do fim. Nenhum botão de página
    // nem de "carregar mais". Uma peça que já está na lista não entra de novo.
    ListModel { id: pecas }
    property int total: 0
    property bool temMais: false
    readonly property int tamanhoParte: 100
    // Onde a próxima parte começa (as `lidas` e a chave da última linha,
    // `continuar`, que o núcleo devolve com cada parte: R-2, a parte seguinte
    // vem depois da última linha vista, e não pelo deslocamento) e os ids que
    // já estão na lista.
    property int lidas: 0
    property string continuar: ""
    property var vistas: ({})
    property int diferentes: 0
    property bool carregando: false
    property int passoPendente: 0
    onCarregandoChanged: if (!carregando) passoPendente = 0
    property int pendenciasXml: 0
    property bool buscou: false
    property bool falhou: false
    property int encontradas: 0
    property int foraDosFiltros: 0
    property double versao: -1

    LembrancaDaTela {
        id: preferencias
        nomeDaTela: "TelaPecas"
        retrato: () => tela.preferenciasDaVisita || filtros.escolhas()
        aplicar: e => filtros.repor(e)
        repetirSeFalhar: true
    }

    function contar(soSeMudou) {
        const pedido = {contadores: true, inativas: filtros.inativas, versao: soSeMudou ? versao : -1}
        Api.consultar(canal + "-contagem", "produtos_buscar", pedido, r => {
            if (!r.ok || r.dados?.precoManual === undefined)
                return
            filtros.totais = r.dados
            versao = r.dados.versao
            if (soSeMudou)
                atualizarPendenciasXml()
        })
    }

    // Não há sinal da troca entre caixas. Só consulta a versão, fora da digitação e com a lista à vista.
    Timer {
        interval: 20000
        repeat: true
        running: tela.StackView.status === StackView.Active && !ServicosDaTela.temJanelinhaAberta
        onTriggered: if (!tela.buscando && !espera.running) tela.contar(true)
    }
    function opcoes(desde) {
        return {ordem: filtros.ordem(), precoManual: filtros.manual, noMinimo: filtros.minimo, semEstoque: filtros.sem,
                grupos: filtros.grupos,
                vistas: desde ? Object.keys(vistas) : []}
    }
    // Para os testes das telas (--textos-da-tela): o texto da busca cujo
    // resultado está na lista.
    property string textoDaLista: ""
    // H09 (7.6): a busca digitada roda fora da linha da janela, pelo canal
    // desta tela (a última vence: a resposta de uma busca velha não chega).
    readonly property string canal: "pecas-" + Api.novaChave()
    // Uma busca pedida e ainda sem resposta.
    property bool buscando: false

    // T038 (achado 10 da revisão 22, R1.33, D24): o número da frase é o mesmo do aviso `xml_pendencias` e do menu,
    // sem as disputas (que esperam o gerente em Diferenças entre caixas).
    function atualizarPendenciasXml() {
        const m = Api.chamar("menu")
        if (!m.ok || !m.dados || !Array.isArray(m.dados.todos))
            return
        const f = m.dados.todos.find(x => x.id === "pecas")
        pendenciasXml = f ? (f.pendencias || 0) : 0
    }

    // D22 (porta única): as pendências se resolvem só no assistente.
    function abrirAssistente() {
        ServicosDaTela.abrir("TelaPendenciasXml", {})
    }

    // A busca digitada (e "Mostrar inativas"): fora da linha da janela.
    function novaBusca() {
        espera.stop()
        laya.largar()
        carregando = false
        const texto = busca.texto
        const comeco = Date.now()
        buscando = true
        Api.consultar(canal, "produtos_buscar", {
            texto: texto,
            inativas: filtros.inativas,
            organizacao: opcoes(0),
            limite: tamanhoParte,
            deslocamento: 0
        }, r => {
            buscando = false
            // A pessoa já digitou outra busca, mas o próximo pedido ainda espera os 160 ms.
            if (espera.running || texto !== busca.texto)
                return
            mostrar(r, texto, "", tamanhoParte)
            anotarBusca(comeco, texto)
        })
    }

    // 025: com a lista na tela, o Laya arruma as primeiras e põe as parecidas no fim. A peça marcada continua marcada; sem
    // escolha da pessoa, marca-se a primeira.
    LayaNaBusca { id: laya }
    // Guardar apenas os deslocamentos feitos, inclusive depois da primeira parte.
    // Os preços, o estoque e os dados das linhas sempre vêm da releitura.
    property var deslocamentos: []
    function restaurarOrdemComum() {
        for (let n = deslocamentos.length - 1; n >= 0; --n) {
            const m = deslocamentos[n]
            pecas.move(m.para, m.de, 1)
        }
        deslocamentos = []
    }
    function reporOrdem(movimentos) {
        deslocamentos = []
        if (filtros.az || !pecas.count || pecas.get(0).codigoExato)
            return
        for (const m of movimentos) {
            // O cadastro pode ter mudado no outro caixa enquanto a ficha estava aberta.
            if (m.de >= pecas.count || pecas.get(m.de).id !== m.id || pecas.get(m.para).id !== m.antes
                    || pecas.get(m.de).grupo !== pecas.get(m.para).grupo) {
                restaurarOrdemComum()
                return
            }
            pecas.move(m.de, m.para, 1)
            deslocamentos.push(m)
        }
    }
    function ordenarSugestoes(ordem) {
        if (filtros.az || (pecas.count && pecas.get(0).codigoExato))
            return false
        const anteriores = deslocamentos
        restaurarOrdemComum()
        // Cada grupo já vem contíguo do núcleo. Conservar a prioridade dos códigos exatos.
        let inicio = 0
        while (inicio < pecas.count && ordem.length) {
            const grupo = pecas.get(inicio).grupo
            let fim = filtros.grupos.length ? inicio + 1 : pecas.count
            while (fim < pecas.count && pecas.get(fim).grupo === grupo)
                ++fim
            let lugar = inicio
            while (lugar < fim && pecas.get(lugar).codigoExato)
                ++lugar
            for (const id of ordem) {
                let j = lugar
                while (j < fim && pecas.get(j).id !== id)
                    ++j
                if (j === fim)
                    continue
                if (j !== lugar) {
                    deslocamentos.push({de:j, para:lugar, id:id, antes:pecas.get(lugar).id})
                    pecas.move(j, lugar, 1)
                }
                ++lugar
            }
            inicio = fim
        }
        return deslocamentos.length !== anteriores.length
            || deslocamentos.some((m, i) => m.de !== anteriores[i].de || m.para !== anteriores[i].para)
    }
    // Lista e sugestões já trazem a mesma chave usada pelo ORDER BY do núcleo.
    function chaveAZ(p) {
        return p.nomeNormalizado + "\u0000" + p.codigo + "\u0000" + p.id
    }
    function posicaoAZ(p) {
        // Inserir sem reordenar a lista inteira. Com dia ou entrada, as sugestões
        // sem data ficam juntas em “Parecidas” no fim de seu próprio grupo.
        const grupos = filtros.grupos
        const destino = grupos.indexOf(p.grupo)
        const chave = chaveAZ(p)
        let inicio = 0, fim = pecas.count
        while (inicio < fim) {
            const meio = Math.floor((inicio + fim) / 2)
            const outra = pecas.get(meio)
            const grupo = grupos.indexOf(outra.grupo)
            const anterior = grupo !== destino ? grupo < destino
                : outra.codigoExato || (filtros.recente && !outra.sugeridaPeloLaya) || chaveAZ(outra) <= chave
            if (anterior)
                inicio = meio + 1
            else
                fim = meio
        }
        return inicio
    }
    function acrescentarSugestoes(parecidas) {
        if (temMais || !parecidas.length)
            return 0
        const grupos = filtros.grupos
        const nomes = {manual:"Preço à mão", minimo:"No mínimo", sem:"Sem estoque"}
        const novas = []
        for (const p of parecidas) {
            if (!p.id || vistas[p.id])
                continue
            const grupo = grupos.length ? filtros.grupoDaSugestao(p) : ""
            if (grupos.length ? !grupo : !filtros.aceita(p))
                continue
            vistas[p.id] = true
            let bloco = nomes[grupo] || ""
            if (filtros.az && filtros.recente)
                bloco += (bloco ? " · " : "") + "Parecidas"
            novas.push(Object.assign({}, p, {grupo, bloco, entrada:""}))
        }
        if (!novas.length)
            return 0
        if (filtros.az) {
            for (const p of novas)
                pecas.insert(posicaoAZ(p), p)
        } else if (!grupos.length) {
            pecas.append(novas)
        } else {
            // Inserir numa seção anterior muda os índices das seguintes.
            // A ordem do Laya será aplicada de novo sobre os índices atualizados.
            restaurarOrdemComum()
            let posicao = 0
            for (const grupo of grupos) {
                while (posicao < pecas.count && pecas.get(posicao).grupo === grupo)
                    ++posicao
                for (const p of novas)
                    if (p.grupo === grupo)
                        pecas.insert(posicao++, p)
            }
        }
        encontradas += novas.length
        return novas.length
    }
    function pedirAoLaya(texto, voltando) {
        const aplicar = r => {
            if (textoDaLista !== texto || busca.texto !== texto || buscando || espera.running)
                return
            if (voltando && r.provisoria)
                return
            if (pecas.count && pecas.get(0).codigoExato)
                return
            const naPrimeira = lista.currentIndex <= 0 && !buscas.textoReposto && !laya.marcou
            const novas = acrescentarSugestoes(r.parecidas)
            if (!ordenarSugestoes(r.ordem) && !novas)
                return
            laya.trocouEm = Date.now()
            if (naPrimeira)
                lista.currentIndex = 0
            else if (voltando || (novas && (filtros.az || filtros.grupos.length)))
                lista.forceLayout() // a seleção já acompanha a peça, inclusive se a próxima ação for Enter
        }
        laya.pedir(texto, filtros.inativas, aplicar, voltando ? () => aplicar({ordem: [], parecidas: []}) : null)
    }

    // T067 (bug 22, BUG-20261121-QL7R; texto N do proprietário, 21/11/2026): o
    // Enter só abre a peça marcada quando a lista na tela é a da busca do texto
    // que está no campo. O leitor de código de barras "digita" o código em
    // poucos milissegundos e manda o Enter na hora, antes de a espera de 160 ms
    // (espera) soltar a busca: a lista ainda era a de antes, e o Enter abria a
    // ficha da peça consultada antes. Agora, nesse caso, a busca do texto atual
    // sai na hora e a pessoa escolhe na lista (como no EscolherPeca); o texto
    // fica selecionado, para a próxima leitura trocar o código em vez de se
    // juntar a ele. Com a lista já certa, o Enter abre a peça marcada, como
    // sempre. (Sai o RC2-4, que abria sozinho a 1ª peça quando a busca a
    // caminho chegasse: a pessoa via a ficha sem ter visto a lista.)
    function confirmar() {
        if (falhou || espera.running || buscando || textoDaLista !== busca.texto) {
            if (espera.running || !buscando) {
                espera.stop()
                novaBusca()
            }
            busca.focar()
            return
        }
        abrirPeca(lista.currentIndex)
    }

    // A lista do começo. Com manterSelecao (ao voltar de uma peça), lê de novo
    // até onde a pessoa já tinha rolado e fica na mesma peça, se ela ainda
    // estiver na lista.
    function buscar(manterSelecao) {
        // Pelo caminho de sempre (ao voltar de uma peça, depois de importar):
        // esta leitura é a mais nova, e a busca que estava a caminho não vale.
        espera.stop()
        Api.esquecer(canal)
        buscando = false
        carregando = false
        const anterior = manterSelecao && lista.currentIndex >= 0 && lista.currentIndex < pecas.count
                         ? pecas.get(lista.currentIndex).id : ""
        const ate = manterSelecao ? Math.max(pecas.count, tamanhoParte) : tamanhoParte
        const texto = busca.texto
        const comeco = Date.now()
        const posicao = lista.contentY - lista.originY
        // Evita que a animação da trave desfaça a volta à posição de leitura.
        lista.semRolar(() => mostrar(Api.chamar("produtos_buscar", parte(0, Math.min(ate, 1000), "")), texto, anterior, ate))
        if (anterior && lista.currentItem?.item.id === anterior) {
            lista.forceLayout()
            lista.contentY = lista.originY + Math.max(0, Math.min(posicao, lista.contentHeight - lista.height))
            lista.forceLayout()
            lista.positionViewAtIndex(lista.currentIndex, ListView.Contain)
        }
        anotarBusca(comeco, texto)
    }

    // A lista do começo com a primeira parte (r) da busca de `texto`: lê mais
    // até `ate` e fica na peça `anterior`, se ela ainda estiver na lista.
    function mostrar(r, texto, anterior, ate) {
        falhou = !r.ok
        if (r.ok) {
            // Não voltar à ordem provisória por um quadro enquanto o Laya responde.
            // Uma mudança na busca ou nos resultados invalida a ordem anterior.
            const voltando = anterior !== "" && texto === textoDaLista
            const movimentos = voltando ? deslocamentos : []
            deslocamentos = []
            textoDaLista = texto
            pecas.clear()
            lidas = 0
            continuar = ""
            vistas = {}
            diferentes = 0
            total = r.dados.total || 0
            encontradas = r.dados.totalFiltrado ?? r.dados.itens.length
            foraDosFiltros = r.dados.foraDosFiltros || 0
            acrescentar(r.dados)
            while (temMais && pecas.count < ate) {
                if (!maisUmaParte(Math.min(ate - pecas.count, 1000)))
                    break
            }
            reporOrdem(movimentos)
            let indice = pecas.count > 0 && !buscas.textoReposto ? 0 : -1
            if (anterior !== "") {
                for (let i = 0; i < pecas.count; i++) {
                    if (pecas.get(i).id === anterior) {
                        indice = i
                        break
                    }
                }
            }
            lista.currentIndex = indice
            if (indice <= 0)
                ServicosDaTela.rolarSuave(lista, lista.originY)
            pedirAoLaya(texto, voltando)
            if (anterior && indice >= 0 && pecas.get(indice).id === anterior)
                laya.marcou = true
        } else {
            laya.largar()
            if (buscas.textoReposto) {
                temMais = false
                pecas.clear()
                total = 0
                lidas = 0
                continuar = ""
                vistas = {}
                diferentes = 0
                lista.currentIndex = -1
            }
            ServicosDaTela.avisar(r.erro, "erro", {botao: "Tentar de novo", acao: () => tela.novaBusca(), assunto: "buscaPecas"})
        }
        buscou = r.ok
    }

    // Para os testes das telas (--textos-da-tela): quando a lista de uma busca
    // ficou pronta e quanto levou desde o pedido (TESTE_BUSCA_PRONTA:<quando,
    // em ms desde 1970>:<ms>:<texto>).
    function anotarBusca(comeco, texto) {
        if (ServicosDaTela.textosDaTela)
            console.info("TESTE_BUSCA_PRONTA:" + Date.now() + ":" + (Date.now() - comeco) + ":" + texto)
    }

    // Uma parte da lista, depois das que já vieram (na ordem da lista inteira).
    function parte(desde, quantas, depois) {
        return {
            texto: busca.texto,
            inativas: filtros.inativas,
            organizacao: opcoes(desde),
            limite: quantas,
            deslocamento: desde,
            continuar: depois
        }
    }

    function acrescentar(dados) {
        const chegaram = dados.itens || []
        const novas = []
        for (const p of chegaram) {
            if (!vistas[p.id]) {
                vistas[p.id] = true
                novas.push(Object.assign({bloco: "", entrada: "", grupo: ""}, p))
            }
        }
        lidas = dados.lidas || 0
        continuar = dados.continuar || ""
        diferentes += novas.length
        if (novas.length > 0)
            pecas.append(novas)
        temMais = !!dados.temMais && chegaram.length > 0
    }

    // A próxima parte, no fim da lista. Devolve se veio.
    function maisUmaParte(quantas) {
        // Com uma busca nova a caminho, a lista na tela já é velha.
        if (!temMais || carregando || buscando || espera.running || textoDaLista !== busca.texto || falhou)
            return false
        carregando = true
        const pedido = parte(lidas, quantas || tamanhoParte, continuar)
        // Ao rolar, a janela não espera pelo estoque e pela ordem do cadastro inteiro.
        // Só a reposição da posição na volta da ficha precisa das partes em sequência.
        if (!quantas) {
            const origem = vistas
            Api.consultar(canal, "produtos_buscar", pedido, r => {
                if (origem === vistas && carregando && !buscando)
                    receberParte(r)
            })
            return true
        }
        return receberParte(Api.chamar("produtos_buscar", pedido))
    }
    function receberParte(r) {
        if (r.ok) {
            acrescentar(r.dados)
            if (passoPendente && lista.currentIndex < lista.count - 1)
                lista.andarNaLista(passoPendente)
        } else {
            temMais = false
            ServicosDaTela.avisar(r.erro, "erro")
        }
        carregando = false
        return r.ok
    }

    // Perto do fim (a última linha à vista a 30 do fim, ou a linha atual nas
    // 12 últimas, pelo teclado): a próxima parte vem sozinha. Antes de a lista
    // se arrumar na tela não há linha à vista (-1), e nada vem antes da hora.
    function talvezMais() {
        if (!temMais || carregando || lista.count === 0)
            return
        const ultimaAVista = lista.indexAt(lista.width / 2, lista.contentY + lista.height - 1)
        if ((lista.atYEnd && lista.contentY > lista.originY) || ultimaAVista >= lista.count - 30 || lista.currentIndex >= lista.count - 12)
            Qt.callLater(maisUmaParte)
    }

    function abrirPeca(indice) {
        // T058 (pedido do proprietário, 20/11/2026): com uma janelinha aberta
        // por cima (ex.: Pendências de identificação), o toque que passa por
        // ela não abre a peça da linha de trás. O Qt entrega o toque também às
        // linhas de baixo da janelinha (TapHandler); a tela de trás fica como
        // estava.
        const abertas = ServicosDaTela.janelinhasAbertas
        if (abertas.some(j => ServicosDaTela.janelinhaViva(j)) || laya.acabouDeTrocar())
            return
        if (indice >= 0 && indice < pecas.count) {
            const id = pecas.get(indice).id
            laya.aprender(textoDaLista, id)
            ServicosDaTela.abrir("TelaPeca", { produtoId: id })
        }
    }

    function novaPeca(comBusca) {
        ServicosDaTela.abrir("TelaPeca", { produtoId: "" })
        if (comBusca !== true)
            return
        // Somente o nome ainda vazio da ficha que acabou de abrir. O rascunho é o da própria ficha.
        const ficha = tela.StackView.view?.currentItem
        if (ficha?.nova && ficha.ficha && !ficha.carregando) {
            const falta = ficha.pendenciasDeValidacao().find(p => p.chave === "nome")
            if (falta) {
                falta.item.texto = textoDaLista
                ficha.marcarAlterado()
            }
        }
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
            novaBusca()
        } else {
            ServicosDaTela.voltar()
        }
    }

    Timer {
        id: espera
        interval: 160
        onTriggered: tela.novaBusca()
    }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active && !ServicosDaTela.temJanelinhaAberta
        onActivated: tela.novaPeca()
    }

    // Setas e Page Up/Down mexem na lista enquanto se digita na busca, pela
    // lista inteira (N04): na última linha, a próxima parte vem antes de andar.
    function avancar(passo) {
        if (lista.currentIndex + passo >= lista.count && temMais) {
            tela.maisUmaParte()
            if (carregando) {
                passoPendente = passo
                return
            }
        }
        if (lista.currentIndex < lista.count - 1)
            lista.andarNaLista(passo)
    }
    function navegar(evento) {
        if (evento.modifiers & (Qt.ControlModifier | Qt.AltModifier))
            return
        if (![Qt.Key_Down, Qt.Key_PageDown, Qt.Key_Up, Qt.Key_PageUp].includes(evento.key))
            return
        evento.accepted = true
        laya.marcou = laya.marcou || lista.count > 0
        if (evento.key === Qt.Key_PageDown || evento.key === Qt.Key_Down)
            avancar(evento.key === Qt.Key_Down ? 1 : 8)
        else if (lista.currentIndex !== 0)
            lista.andarNaLista(evento.key === Qt.Key_Up ? -1 : -8)
    }
    Keys.onPressed: evento => navegar(evento)

    ColumnLayout {
        id: coluna
        anchors.fill: parent
        anchors.leftMargin: Tema.medida.margem
        anchors.rightMargin: Tema.medida.margem
        // 016 T011 (D20): sem margem embaixo; a folga fica depois do último item da lista.
        anchors.topMargin: Tema.medida.topo
        spacing: Tema.baixo ? Tema.e1 : Tema.medio ? Tema.e2 : Tema.medida.entreNumeros

        Cabecalho {
            titulo: "Peças"
            sensivel: true
            subtitulo: tela.total === 0 ? "Nenhuma peça cadastrada" : tela.total === 1 ? "1 peça cadastrada"
                       : filtros.numero(tela.total) + " peças cadastradas"
            Layout.fillWidth: true
            Botao {
                text: "Etiquetas"
                icone: "etiqueta"
                tipo: "secundario"
                onClicked: ServicosDaTela.abrir("TelaEtiquetas", {})
            }
            Botao {
                text: "Importar XML"
                icone: "importar"
                tipo: "secundario"
                onClicked: tela.importacao().abrirCom()
            }
            Botao {
                text: "Nova peça"
                icone: "mais"
                atalho: "F2"
                onClicked: tela.novaPeca()
            }
        }

        Campo {
            id: busca
            objectName: "campoBuscaPecas"
            icone: "busca"
            atalho: "F11"
            camera: true
            altura: Tema.medida.busca
            tamanhoFonte: Tema.letra.lista.pixelSize
            dica: Tema.estreito ? "Código, nome ou carro" : "Buscar peça por código, descrição, marca, carro ou ano"
            Layout.fillWidth: true
            Layout.topMargin: Tema.baixo ? 0 : Tema.e2
            onEditado: espera.restart()
            onConfirmado: tela.confirmar()
        }

        // 023: o lembrete que se dispensa e volta em 45 minutos é o do abismo, no Início. Aqui a frase fica enquanto houver
        // item esperando, com o mesmo texto dele (contrato §8 da 016).
        FiltrosPecas {
            id: filtros
            objectName: "filtrosPecas"
            Layout.fillWidth: true
            pendencias: tela.pendenciasXml
            destino: lista.count > 0 ? lista : null
            resultados: tela.buscou && tela.textoDaLista.trim() !== "" ? tela.encontradas : -1
            onAssistente: tela.abrirAssistente()
            onMudou: recontar => {
                tela.preferenciasDaVisita = null
                preferencias.agora()
                if (recontar)
                    tela.contar()
                tela.novaBusca()
            }
        }

        SuperficieCartao {
            id: quadro
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: Tema.medida.linha
            Layout.preferredHeight: tela.height
            Layout.maximumHeight: pecas.count && !tela.temMais
                ? lista.anchors.topMargin + lista.contentHeight : Infinity
            Layout.alignment: Qt.AlignTop
            radius: cabecalho.visible ? Tema.raioCartao : 0
            readonly property real espaco: tela.height - coluna.y - y
            property bool pilulaCobre: false
            function verPilula() {
                pilulaCobre = limpar.visible && lista.footerItem !== null && limpar.y < lista.y + lista.contentHeight - lista.footerItem.height
            }
            onEspacoChanged: Qt.callLater(verPilula)

            LinhaPeca.CabecalhoPecas {
                id: cabecalho
                objectName: "cabecalhoDePecas"
                width: parent.width
            }
            ListaBase {
                id: lista
                objectName: "listaDePecas"
                anchors.fill: parent
                anchors.topMargin: cabecalho.visible ? cabecalho.height : 0
                model: pecas
                cobertoEmbaixo: limpar.visible ? Math.max(0, y + height - limpar.y) : 0
                // Só no fim da rolagem, e só se a pílula ficaria em cima da última peça.
                footer: FolgaDoFim {
                    objectName: "fimDeListaDePecas"
                    height: quadro.pilulaCobre ? limpar.height + Tema.e5 + Tema.e2 : Tema.margem
                }
                onContentHeightChanged: Qt.callLater(quadro.verPilula)
                reuseItems: true
                section.property: "bloco"
                section.delegate: SeparadorDeBloco {
                    required property string section
                    tituloDoBloco: section
                    height: section === "" ? 0 : implicitHeight
                    visible: section !== ""
                }
                onCurrentIndexChanged: { tela.passoPendente = 0; tela.talvezMais() }
                onContentYChanged: tela.talvezMais()
                onAtYEndChanged: if (atYEnd) tela.talvezMais()
                onCountChanged: tela.talvezMais()
                onHeightChanged: tela.talvezMais()
                delegate: LinhaPeca {
                    required property int index
                    // Solta a referência do ListModel antes de outra busca esvaziar a lista.
                    property bool emEspera: false
                    ListView.onPooled: emEspera = true
                    ListView.onReused: emEspera = false
                    // Uma cópia: a linha ligada ao registro vivo se refazia no meio da arrumação do Laya.
                    item: emEspera ? ({}) : Object.assign({}, pecas.get(index))
                    Keys.onPressed: evento => tela.navegar(evento)
                    indice: index
                    atual: lista.currentIndex === index
                    onAbrir: {
                        if (!tela.falhou && !tela.buscando && !espera.running && tela.textoDaLista === busca.texto)
                            tela.abrirPeca(index)
                    }
                }
            }
            Botao {
                id: limpar
                objectName: "limparFiltros"
                visible: filtros.ligados
                // Flutua no canto de baixo da janela, por cima das linhas, sem tomar o lugar de nenhuma (dono, 30/12/2026).
                anchors.right: parent.right
                anchors.rightMargin: Tema.raioCartao
                y: quadro.espaco - height - Tema.e5
                onVisibleChanged: Qt.callLater(quadro.verPilula)
                onYChanged: Qt.callLater(quadro.verPilula)
                text: "Limpar filtros"
                tipo: "secundario"
                onClicked: { filtros.limpar(); busca.focar() }
            }
            Flickable {
                id: areaVazia
                anchors.fill: lista
                visible: pecas.count === 0
                clip: true
                contentHeight: Math.max(height, vazio.implicitHeight + Tema.e4)
                boundsBehavior: Flickable.StopAtBounds
                ArrastoLista {}
                SeguirFoco { rolagem: areaVazia }
                ColumnLayout {
                    id: vazio
                    x: Tema.e2
                    width: areaVazia.width - 2 * x
                    y: (areaVazia.contentHeight - height) / 2
                    spacing: Tema.e1
                    readonly property bool loja: tela.total === 0 && !filtros.ligados
                    readonly property bool fora: filtros.ligados && tela.foraDosFiltros > 0
                    readonly property bool texto: tela.textoDaLista.trim() !== ""
                    readonly property bool retirar: filtros.ligados && (!texto || fora)
                    EstadoVazio {
                        Layout.fillWidth: true
                        titulo: !tela.buscou ? tela.falhou ? "Não consegui buscar as peças." : "Buscando as peças…"
                            : vazio.loja ? "Nenhuma peça cadastrada ainda"
                            : vazio.fora && vazio.texto ? "“" + tela.textoDaLista + "” não está nesta lista"
                            : vazio.retirar ? "Nenhuma peça com estes filtros" : "Nada encontrado"
                        texto: !tela.buscou ? "" : vazio.loja
                            ? "Cadastre as peças com os carros em que servem: assim o balcão acha tudo por um campo só."
                            : vazio.fora && vazio.texto ? (tela.foraDosFiltros === 1 ? "Há 1 peça fora dos filtros ligados."
                                : "Há " + filtros.numero(tela.foraDosFiltros) + " peças fora dos filtros ligados.")
                            : vazio.retirar ? "" : "Nenhuma peça combina com “" + tela.textoDaLista + "”. Tente só uma parte do código ou do nome."
                        acao: !tela.buscou ? tela.falhou ? "Tentar de novo" : "" : vazio.loja ? "Cadastrar a primeira peça"
                            : vazio.retirar ? "" : "Cadastrar “" + tela.textoDaLista + "”"
                        iconeDaAcao: tela.buscou && !vazio.retirar ? "mais" : ""
                        onAcionado: {
                            if (tela.falhou)
                                tela.novaBusca()
                            else
                                tela.novaPeca(!vazio.loja)
                        }
                    }
                    LinkAcao {
                        Layout.alignment: Qt.AlignHCenter
                        visible: tela.buscou && vazio.loja
                        text: "Importar XML"
                        onClicked: tela.importacao().abrirCom()
                    }
                }
            }
        }
        Item {
            Layout.fillHeight: true
            Layout.preferredHeight: 0
            // Só toma a sobra da lista curta: a comprida vai até a borda da janela.
            visible: pecas.count > 0 && quadro.Layout.maximumHeight < quadro.espaco
        }
    }

    // Para os testes das telas (--textos-da-tela): quantas linhas a lista tem,
    // quantas peças diferentes, se ainda há mais (1/0) e a linha atual. Sem
    // tamanho: não aparece e não se toca.
    Item {
        readonly property string nomeAcessivel: "TESTE_LISTA:" + pecas.count + ":" + tela.diferentes + ":"
                                                + (tela.temMais ? 1 : 0) + ":" + lista.currentIndex
    }
    // O texto cuja busca está na lista (roteiro telas_busca_rapida.py, 7.6).
    Item {
        readonly property string nomeAcessivel: "TESTE_BUSCA:" + tela.textoDaLista
    }
    // H09 (7.6), só com --textos-da-tela: um relógio de 16 ms anota no registro
    // cada pausa da linha da janela maior que 50 ms (TESTE_PAUSA:<quando, em ms
    // desde 1970>:<pausa em ms>). O roteiro da digitação rápida lê essas linhas.
    Timer {
        property real ultimo: 0
        interval: 16
        repeat: true
        running: ServicosDaTela.textosDaTela
        onTriggered: {
            const agora = Date.now()
            if (ultimo > 0 && agora - ultimo > 50)
                console.info("TESTE_PAUSA:" + agora + ":" + (agora - ultimo))
            ultimo = agora
        }
    }

    StackView.onActivated: {
        contar()
        buscar(true)
        atualizarPendenciasXml()
        if (rascunhoRecuperado) {
            const guardado = rascunhoRecuperado
            rascunhoRecuperado = null
            importacao().continuar(guardado, trabalhoDesativadoId)
        } else {
            // T067: de volta de uma ficha, o texto da busca fica selecionado:
            // uma leitura nova (ou o que se digitar) troca o texto de antes, em
            // vez de se juntar a ele.
            busca.focar()
        }
    }
    BuscasDaTela { id: buscas; nomeDaTela: "busca/TelaPecas"; onBuscaReposta: tela.buscar() }
    StackView.onRemoved: buscas.sair()
    Component.onCompleted: {
        if (trabalhoDesativadoId === "") {
            buscas.iniciar()
            preferencias.ler()
            const doInicio = Array.isArray(filtrosIniciais)
            if (doInicio) {
                // “Ver todos” traz uma consulta temporária. Entrar e voltar
                // pela seta não substitui as escolhas salvas nesta tela.
                preferenciasDaVisita = filtros.escolhas()
                filtros.inativas = filtros.manual = filtros.emBlocos = false
                filtros.minimo = filtrosIniciais.includes("minimo")
                filtros.sem = filtrosIniciais.includes("sem")
            }
            buscas.mostrar(busca, "pecas", "", buscaInicial !== "" || doInicio, "", buscaInicial)
        } else if (buscaInicial !== "")
            busca.texto = buscaInicial
    }
    Component.onDestruction: {
        Api.esquecer(canal)
        Api.esquecer(canal + "-contagem")
    }

    Loader {
        id: importador
        active: false
        sourceComponent: ImportarCadastros {
            onImportou: {
                tela.contar()
                tela.atualizarPendenciasXml()
                tela.buscar()
            }
            onClosed: {
                tela.atualizarPendenciasXml()
                // T083 (OPUS-E-12): como ao voltar da ficha (T067), o texto fica selecionado e a leitura seguinte o troca.
                if (tela.StackView.status === StackView.Active)
                    busca.focar()
            }
        }
    }
}
