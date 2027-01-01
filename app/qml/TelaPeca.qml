import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// As vistas da ficha compartilham os campos, a conferência e o rascunho.
FocusScope {
    id: tela
    property string produtoId: ""
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: nova ? (servico ? "Novo serviço" : "Nova peça")
                                              : ficha && ficha.nome ? ficha.nome : servico ? "Serviço" : "Peça"
    property var ficha: null
    // FALHA-04: chave do salvar e da variação (novas ao abrir e depois de
    // dar certo: o próximo salvar já é uma alteração da mesma peça).
    property string chave: Api.novaChave()
    property string chaveVariacao: Api.novaChave()
    property var precos: []
    // 0.9.20 ("Acompanhar tabela principal", decisão do proprietário de 20/12/2026). `acompanha`: o que a ficha mostra
    // agora (digitar um preço ou um lucro desliga). `acompanhaGravado`, `precosGravados` e `custoGravado`: a peça como
    // veio do cadastro. `estadoPrecos`: a referência a esses preços; o núcleo recusa mexer neles se já são outros.
    property bool acompanha: true
    // A escolha local pode voltar ao desligar o interruptor, mas não pode
    // substituir o desconto gravado enquanto o preço acompanha a tabela.
    property string descontoGravado: ""
    property string descontoDaFicha: ""
    // Só existe enquanto a digitação do desconto afastou a ficha da tabela.
    property var descontoAntesDeDigitar: null
    readonly property string descontoDaTabela: (servico ? sugestoes.descontoServico : sugestoes.descontoPeca) || ""
    onDescontoDaTabelaChanged: if (acompanha && descontoMaximo) descontoMaximo.texto = descontoDaTabela
    onAcompanhaChanged: if (descontoMaximo) descontoMaximo.texto = acompanha ? descontoDaTabela : descontoDaFicha
    property bool acompanhaGravado: true
    // Desligou no interruptor, sem digitar preço nem lucro.
    property bool desligou: false
    property var precosGravados: []
    property string custoGravado: ""
    property string estadoPrecos: ""
    // O que mudou no cadastro com a ficha aberta: [{ nome, antes, depois, custo, outro }]. Fica à vista até salvar.
    property var precosQueMudaram: []
    property var sugestoes: ({ marcas: [], categorias: [], montadoras: [], modelos: [], locais: [], unidades: [], origens: [], csosns: [] })
    property var tributacao: null
    property alias alterado: comparacao.alterado
    RascunhoDaTela.ComparacaoDaFicha { id: comparacao }
    AvisoDaEdicao { id: avisoDaEdicao; trabalho: comparacao; temSalvar: true; alterado: tela.alterado }
    // 016 T085 (dono, 09/12): depois de salvar aqui, sem nada mudado, o botão "Salvar" vira "Nova peça": a peça já
    // está guardada, então abrir uma ficha em branco não perde nada. O F2 continua só salvando (dono, 10/12).
    property bool salvouAqui: false
    // Revisão Sonnet (achado 2): o salvar é síncrono; um duplo-clique ou Enter repetido cairia no "Nova peça"
    // que acabou de aparecer e abriria uma ficha em branco sem a pessoa pedir. Logo depois de salvar, ele espera 1 s.
    // Um Timer, não o relógio do sistema: um acerto de hora para trás não deixa o botão parado (2ª revisão, achado 3).
    Timer { id: guardaNovaPeca; interval: 1000 }
    readonly property bool mostraNovaPeca: salvouAqui && !alterado && !apagada && !nova
    property bool carregando: true
    property string vista: "principal"
    property var posicoes: ({})
    property bool mostrarOutros: vista === "precos"
    onMostrarOutrosChanged: {
        if (mostrarOutros && vista !== "precos") mudarVista("precos")
        else if (!mostrarOutros && vista === "precos") mudarVista("principal")
    }
    property var movimentos: []
    readonly property bool consulta: apagada
    readonly property bool comLucro: verCustos && !Tema.ocultarGrupo("custos_ficha")
    readonly property bool mostraTaxa: comissao.visible || (painelVariacao.visible && varTaxa.visible)
    readonly property bool temTaxaVisivel: (comissao.visible && comissao.texto.trim() !== "")
        || (painelVariacao.visible && varTaxa.visible && varTaxa.texto.trim() !== "")
    readonly property bool duas: corpo.width >= Tema.medida.janelinhaMaxima
    readonly property bool compacta: duas && height <= Tema.medida.janelinha + Tema.e6
    readonly property real vao: compacta ? Tema.e3 : Tema.medida.entreCartoes
    readonly property string registro: {
        if (!ficha || nova) return ""
        const quem = (verbo, por, em) => verbo + (por ? " por " + por : "") + " em " + dataHora(em)
        const linhas = []
        if (ficha.criadoEm) linhas.push(quem("Cadastrada", ficha.criadoPor, ficha.criadoEm))
        if (ficha.atualizadoEm && ficha.atualizadoEm !== ficha.criadoEm)
            linhas.push(quem("Alterada", ficha.atualizadoPor, ficha.atualizadoEm))
        return linhas.join("  ·  ")
    }
    function lerMovimentos() {
        movimentos = []
        if (nova || servico) return
        const r = Api.chamar("produto_abrir", {id: ficha.id, movimentos: true})
        if (r.ok) movimentos = r.dados.movimentos || []
        else ServicosDaTela.avisar(r.erro, "erro")
    }
    function mudarVista(destino, foco) {
        if (destino === vista) return
        posicoes[vista] = rolagem.contentY
        rolagem.cancelFlick()
        rolagem.forceActiveFocus()
        vista = destino
        mostrarOutros = destino === "precos"
        if (destino === "estoque") lerMovimentos()
        const y = posicoes[destino] || 0
        Qt.callLater(() => {
            if (vista !== destino) return
            rolagem.contentY = Math.min(y, Math.max(0, rolagem.contentHeight - rolagem.height))
            if (foco && foco.visible && foco.enabled) foco.forceActiveFocus(Qt.TabFocusReason)
        })
        if (alterado && !carregando) timerRascunho.restart()
    }
    function mostrarCampo(campo) {
        if (campo === "ncm" || campo === "cest" || campo === "origem" || campo === "csosn"
                || campo === "anpCodigo" || campo === "anpDescricao" || campo.startsWith("fiscal."))
            mudarVista(servico ? "principal" : "fiscal")
        else if (campo.startsWith("aplicacoes.") || campo.startsWith("equivalentes.") || campo === "peso")
            mudarVista("aplicacoes")
        else if (campo === "observacoes")
            mudarVista(servico ? "principal" : "aplicacoes")
        else if (campo === "comissao" || campo === "descontoMaximo") {
            if (vista !== "precos") mudarVista(servico ? "principal" : "aplicacoes")
        } else if (campo === "custo" || campo === "preco1" || campo === "lucro1") {
            if (vista !== "precos") mudarVista(servico && campo !== "preco1" ? "precos" : "principal")
        } else if (/^(preco|lucro|oferta)/.test(campo))
            mudarVista("precos")
        else if (vista !== "estoque" || !["estoqueMinimo", "estoqueInicial", "local"].includes(campo))
            mudarVista("principal")
    }
    function salveAntes(mensagem, voltarPara) {
        ServicosDaTela.avisar(mensagem, "info")
        voltarDepoisDeSalvar = voltarPara
        salvarNoAlto.forceActiveFocus(Qt.TabFocusReason)
    }
    property Item voltarDepoisDeSalvar: null
    function configurarPrecos() {
        if (alterado && !guardarRascunhoAgora()) return
        ServicosDaTela.abrir("TelaConfiguracoes", {secao: "vendas"})
    }
    function alteracaoProtegida() {
        if (!fichaBase || consulta) return false
        const dados = coletar()
        return !comparacao.iguais(dados.comissao, fichaBase.comissao, "comissao")
            || !comparacao.iguais(dados.descontoMaximo, fichaBase.descontoMaximo, "descontoMaximo")
            || (!nova && (dados.acompanha !== acompanhaGravado || dados.precos.some(p => p.digitado !== "")
                || !comparacao.iguais(dados.custo, custoGravado, "custo")))
    }

    // R1 (REC-1 / REC-2): retrato único do estado da ficha e indicador honesto de rascunho guardado.
    property var rascunhoRecuperado: null
    // T081 F5: a ficha (no formato do `coletar()`) como estava quando o rascunho começou; vai junto no retrato.
    property var fichaBase: null
    property var retirarBarras: []
    readonly property var barrasExtras: {
        const lista = fichaBase && Array.isArray(fichaBase.gtins) ? fichaBase.gtins : []
        return lista.map(g => g.gtin).filter((c, i, todos) => c !== fichaBase.codigoBarras && todos.indexOf(c) === i)
    }
    // T081 F3: rascunho retomado → a guia acende no que falta; vindo dos Rascunhos → salvar volta para lá.
    property bool guiarAoAbrir: false
    property bool voltarAoConcluir: false
    property bool novoServico: false
    property var aoCadastrarNaOrdem: null
    property string trabalhoDesativadoId: ""
    property alias rascunhoId: comparacao.rascunhoId
    property alias rascunhoStatus: comparacao.rascunhoStatus
    property alias rascunhoFalhou: comparacao.rascunhoFalhou
    // 016 T080: na janela baixa e estreita (ex.: 480x340), o topo (seta, nome e botões, com o olho) rola junto
    // com a ficha, como no Financeiro: fixo, ele ocupava mais da metade da altura e a ficha não tinha onde rolar
    // (dev1d P6 A3/A13 e A8). O Esc continua voltando. Só na fina: deitada e larga (ex.: 900x520) o topo cabe numa
    // linha e continua fixo, com o recorte do destaque abaixo dele (A10).
    readonly property bool topoRola: Tema.baixo && Tema.fino
    // A ficha tem permissão própria. A loja pode alterá-la em outro caixa.
    property bool custosSuspensos: false
    property bool escolhendoCusto: false
    property bool custoAdiado: false
    readonly property bool verCustos: !!ficha && !!ficha.verCustos && !custosSuspensos
    ConferirConsulta {
        running: tela.visible && !!tela.ficha && !tela.carregando && ServicosDaTela.disponivel
        proteger: [resumoPrecos, precosDaPeca, historicoDaPeca, conferirPrecos]
        onConferir: if (!tela.custoAdiado) tela.conferirAcessoAosCustos()
    }

    function conferirAcessoAosCustos(escolha) {
        if (!ficha || carregando || escolhendoCusto || !ServicosDaTela.disponivel)
            return
        custoAdiado = false
        const pode = ServicosDaTela.podeGerente("custos_ficha", false, true)
        if (!pode && ficha.verCustos) {
            custosSuspensos = true
            if (conferirPrecos.visible)
                conferirPrecos.ocultarPrecos()
        }
        if (pode === !!ficha.verCustos) {
            custosSuspensos = false
            return
        }
        // Uma edição protegida continua no rascunho até o gerente liberar de novo.
        if (!pode && (!comparacao.iguais(campoCusto.texto, custoGravado, "custo")
                     || linhasDePreco().some(l => l.digitado === "lucro")))
            return
        const r = nova ? Api.chamar("produto_novo") : Api.chamar("produto_abrir", { id: ficha.id })
        if (!r.ok || !!r.dados.verCustos !== pode)
            return
        // O rascunho aberto sem a permissão veio sem custo nem lucro.
        // Só a nova leitura autorizada pode trazer o que a pessoa anotou.
        let anotacao = null
        if (pode && rascunhoId) {
            const salvo = Api.chamar("trabalho_abrir", { id: rascunhoId })
            if (!salvo.ok) {
                custosSuspensos = true
                return
            }
            anotacao = salvo.dados?.estado
        }
        // Atualizar só os preços. Não tocar no nome, no foco, nas outras edições nem no tipo de serviço.
        const atual = r.dados
        const custoAnotado = anotacao?.ficha?.custo
        const custoInicial = anotacao?.base?.custo
        const igual = (a,b) => comparacao.iguais(a,b,"custo")
        let repor = typeof custoAnotado === "string" && !igual(custoAnotado,custoInicial || "")
        if (!nova && typeof custoInicial === "string" && typeof custoAnotado === "string"
                && !igual(atual.custo,custoAnotado)
                && (escolha || (repor && !igual(atual.custo,custoInicial)))) {
            // Se a ficha ou a anotação mudar durante a pergunta, conferir o par de novo.
            if (!escolha || escolha.agora !== atual.custo || escolha.anotado !== custoAnotado) {
                escolhendoCusto = true
                timerRascunho.stop()
                const valores = { chave: "custo", rotulo: "Custo", custoDaFicha: true,
                                  agora: atual.custo, anotado: custoAnotado }
                ServicosDaTela.escolherDoRascunho([valores], resposta => {
                    tela.escolhendoCusto = false
                    tela.conferirAcessoAosCustos(Object.assign({}, valores, { lado: resposta.custo }))
                    if (tela.alterado && !tela.escolhendoCusto)
                        timerRascunho.restart()
                }, () => {
                    tela.escolhendoCusto = false
                    tela.custoAdiado = true
                    tela.aoEsc()
                })
                return
            }
            repor = escolha.lado === "anotado"
        }
        const escritos = coletar().precos
        carregando = true
        ficha = Object.assign({}, ficha, { verCustos: pode, custo: atual.custo, precos: atual.precos,
                                         estadoPrecos: atual.estadoPrecos, historico: atual.historico })
        estadoPrecos = atual.estadoPrecos || ""
        custoGravado = atual.custo || ""
        campoCusto.texto = custoGravado
        precosGravados = atual.precos
        precos = atual.precos
        custosSuspensos = false
        recalcularPrecos()
        const base = coletar().precos
        fichaBase = Object.assign({}, fichaBase, { custo: custoGravado, precos: base, estadoPrecos: estadoPrecos })
        comparacao.fixar(Object.assign({}, comparacao.base, { custo: custoGravado, precos: dadosDaFicha().precos,
                                                             estadoPrecos: estadoPrecos }))
        if (repor)
            campoCusto.texto = custoAnotado
        for (const linha of linhasDePreco()) {
            const antes = escritos.find(p => p.tabela === linha.tabela)
            const anotada = anotacao?.ficha?.precos?.find(p => p.tabela === linha.tabela)
            if (antes && antes.digitado === "preco") {
                linha.campoPreco.texto = antes.preco
                linha.digitado = "preco"
            } else if (anotada?.digitado === "lucro") {
                linha.campoLucro.texto = anotada.lucro
                linha.digitado = "lucro"
            }
        }
        recalcularPrecos()
        carregando = false
        conferirAlteracao()
    }
    readonly property bool nova: !ficha || ficha.id === ""
    property string tipo: "produto"
    readonly property bool servico: tipo === "servico"
    readonly property bool temGrade: !!ficha && !!ficha.gradeItens && ficha.gradeItens.length > 0
    // Parte do fiscal à mostra (pílulas): icms, pis, ipi, combustivel, servico.
    property string blocoFiscal: "icms"
    // Unidades de medida (0.9.18): T da janela de 24 horas das vendas = a
    // abertura da pílula Peças (a tela de Peças embaixo desta, na pilha);
    // aberta por outro caminho (Etiquetas...), a abertura desta tela.
    readonly property string abertaEm: new Date().toISOString()
    function aberturaDasPecas() {
        const pilha = tela.StackView.view
        const pecas = pilha ? pilha.find(item => item.objectName === "telaPecas") : null
        return pecas && pecas.abertaEm ? pecas.abertaEm : tela.abertaEm
    }

    ListModel { id: aplicacoes }
    ListModel { id: equivalentes }
    ListModel { id: fornecedores }

    function fornecedorVazio() {
        return { fornecedorId: "", fornecedor: "", antes: "", codigo: "", fator: "1", detalhe: "", versao: "", retirar: false }
    }

    function adicionarFornecedor() {
        fornecedores.append(fornecedorVazio())
        Qt.callLater(() => {
            const linha = repFornecedores.itemAt(fornecedores.count - 1)
            if (linha) linha.campoNome.focarSempre()
        })
    }

    function tirarFornecedor(i) {
        const linha = repFornecedores.itemAt(i)
        if (!linha || consulta) return
        if (!linha.gravada) {
            fornecedores.remove(i)
            marcarAlterado()
            return
        }
        linha.alternarRetirada()
        marcarAlterado()
        if (alterado) guardarRascunhoAgora()
    }

    function revelarFornecedor(linha) {
        // Não interromper o movimento que leva o cursor até o campo recusado.
        if (linha && linha.visible && linha.comCursor && linha.height <= rolagem.height && !ServicosDaTela.movimentoAtivo)
            seguirFoco._rolarAte(linha.mapToItem(rolagem.contentItem, 0, 0).y, linha.height)
    }

    function linhasPreenchidas() {
        const linhas = []
        for (let i = 0; i < repFornecedores.count; i++) {
            const l = repFornecedores.itemAt(i)
            if (l.gravada || l.campoNome.texto.trim() || l.campoCodigo.texto.trim()) linhas.push(l)
        }
        return linhas
    }

    function preencherFornecedores(atuais, anotados) {
        fornecedores.clear()
        const pendentes = (anotados || []).slice()
        // Um fornecedor pode ter vários códigos. Reserve primeiro as ligações que ainda têm a mesma chave.
        const pares = atuais.map(f => {
            const i = pendentes.findIndex(c => c.fornecedorId === f.fornecedorId && c.antes === f.codigo)
            return i < 0 ? null : pendentes.splice(i, 1)[0]
        })
        atuais.forEach((f, i) => {
            let c = pares[i]
            // Ao escolher o rascunho, só substitua o código de outro caixa se houver um único par possível.
            if (!c) {
                const candidatas = pendentes.filter(x => x.antes && !x.retirar && x.fornecedorId === f.fornecedorId)
                const livres = atuais.filter((x,j) => !pares[j] && x.fornecedorId === f.fornecedorId)
                if (candidatas.length === 1 && livres.length === 1)
                    c = pendentes.splice(pendentes.indexOf(candidatas[0]), 1)[0]
            }
            // Uma retirada nunca passa para a ligação que substituiu a original.
            const versao = f.versao || ""
            fornecedores.append({ fornecedorId: f.fornecedorId, fornecedor: f.fornecedor, antes: f.codigo, versao: versao,
                                  retirar: !!c && !!c.retirar && c.versao === versao,
                                  codigo: c && c.codigo !== c.antes ? c.codigo : f.codigo, fator: f.fator || "1", detalhe: "" })
        })
        for (const c of pendentes) {
            if (c.retirar || (c.antes && c.antes === c.codigo)) continue
            fornecedores.append({ fornecedorId: c.fornecedorId || "", fornecedor: c.fornecedor || "", antes: "",
                                  codigo: c.codigo, fator: "1", detalhe: c.detalhe || "", versao: "", retirar: false })
        }
        if (!fornecedores.count && !consulta)
            fornecedores.append(fornecedorVazio())
    }

    // ---------- Carregar e salvar ----------

    function carregar() {
        custoAdiado = false
        // 016 T085 (achado 4): outra peça (ex.: outro tamanho da grade) não foi salva aqui; o botão volta a "Salvar".
        salvouAqui = false
        chave = Api.novaChave()
        chaveVariacao = Api.novaChave()
        carregando = true
        const s = Api.chamar("produto_sugestoes")
        if (s.ok)
            sugestoes = s.dados
        const r = produtoId ? Api.chamar("produto_abrir", { id: produtoId }) : Api.chamar("produto_novo")
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            ServicosDaTela.voltar()
            return
        }
        if (novoServico && !produtoId && !rascunhoRecuperado)
            r.dados.tipo = "servico"
        preencher(r.dados)
        if (rascunhoRecuperado && rascunhoRecuperado.estado) {
            const rec = rascunhoRecuperado
            rascunhoRecuperado = null
            rascunhoId = rec.resumo ? (rec.resumo.id || "") : ""
            const status = rec.resumo && rec.resumo.atualizadoTexto ? ("Rascunho retomado (" + rec.resumo.atualizadoTexto + ")") : "Rascunho retomado"
            const est = rec.estado
            const anotada = est.ficha && typeof est.ficha === "object" ? est.ficha : null
            // T081 F5: com a base guardada, o que mudou só no cadastro fica; o que mudou nos dois, a pessoa escolhe.
            // Peça NOVA (sem produtoId) não tem cadastro para comparar: a ficha anotada volta como está (bateria
            // tel78a: o 2º Continuar mostrava "O cadastro mudou" com conflito falso nos preços sugeridos).
            const base = est.base && typeof est.base === "object" ? est.base : null
            // A autorização pode ter mudado entre a leitura do rascunho e a da ficha.
            // Não passar valores da consulta anterior à comparação, nem no primeiro quadro.
            if (!verCustos) {
                for (const foto of [base, anotada]) {
                    if (!foto) continue
                    foto.custo = ""
                    foto.historico = ficha.historico
                    for (const linha of foto.precos || []) {
                        linha.lucro = ""
                        if (linha.digitado === "lucro")
                            linha.digitado = ""
                    }
                }
            }
            if (anotada)
                juntarPrecos(anotada, base)
            const m = produtoId && anotada && base ? ServicosDaTela.mesclarRascunho(base, anotada, fichaBase) : null
            if (m && m.conflitos.length > 0) {
                carregando = false
                ServicosDaTela.escolherDoRascunho(m.conflitos.map(c => ({
                    chave: c.chave, rotulo: rotuloDoCampo(c.chave),
                    custoDaFicha: c.chave === "custo",
                    agora: textoDoCampo(c.chave, c.agora), anotado: textoDoCampo(c.chave, c.anotado)
                })), escolhas => {
                    for (const c of m.conflitos)
                        m.ficha[c.chave] = escolhas[c.chave] === "agora" ? c.agora : c.anotado
                    if (escolhas.precos === "agora")
                        m.ficha.acompanha = acompanhaGravado
                    restaurarRetrato(Object.assign({}, est, { ficha: m.ficha }))
                    rascunhoStatus = alterado ? status : ""
                    Qt.callLater(() => {
                        if (!ServicosDaTela.temJanelinhaAberta && !ServicosDaTela.iniciarValidacaoProgressiva(tela, tela.pendenciasDeValidacao) && tela.vista === "principal")
                            nome.focarNoFim()
                    })
                }, () => ServicosDaTela.voltar())
                return
            }
            restaurarRetrato(m ? Object.assign({}, est, { ficha: m.ficha }) : est)
            guiarAoAbrir = true
            rascunhoStatus = alterado ? status : ""
        }
        carregando = false
    }

    // 0.9.20: os preços de uma ficha preenchida (`anotada`, no formato do `coletar()`) sobre os de agora. Volta só o que
    // a pessoa digitou; as outras linhas são as de agora (as gravadas ou, na peça nova, as sugeridas), e o custo da ficha
    // as refaz depois. `base`: a ficha como estava quando ela começou a mexer. Muda `anotada` e `base`.
    function juntarPrecos(anotada, base) {
        const linha = (f, tabela) => (f && Array.isArray(f.precos) ? f.precos : []).find(p => p.tabela === tabela)
        // Um rascunho que não anotou o que foi digitado: é o que está diferente (nada do que a pessoa escreveu se perde).
        const digitado = (p, b) => typeof p.digitado === "string" ? p.digitado
                                   : b && b.preco === p.preco && b.lucro === p.lucro ? "" : "preco"
        precosQueMudaram = oQueMudou(base, fichaBase)
        let digitou = false
        anotada.precos = fichaBase.precos.map(p => {
            const a = linha(anotada, p.tabela)
            const d = a ? digitado(a, linha(base, p.tabela)) : ""
            if (d === "")
                return p
            digitou = true
            return Object.assign({}, p, { lucro: a.lucro, preco: a.preco, digitado: d })
        })
        const desligou = anotada.acompanha === false && (!base || base.acompanha !== false)
        anotada.acompanha = digitou || desligou ? false : acompanhaGravado
        anotada.estadoPrecos = estadoPrecos
        if (base) {
            base.acompanha = acompanhaGravado
            base.estadoPrecos = estadoPrecos
            // Sem isto, a anotação que falta no rascunho antigo pareceria uma mudança no cadastro.
            if (Array.isArray(base.precos))
                base.precos = base.precos.map(p => Object.assign({ digitado: "" }, p))
        }
    }

    // O que mudou no cadastro entre duas fotos da ficha, para a pessoa ver. O que fala de custo ou de lucro leva a marca
    // `custo` (só aparece para quem os vê, com o olho aberto).
    function oQueMudou(antes, agora) {
        const lista = []
        if (!antes || !agora || !Array.isArray(antes.precos))
            return lista
        const reais = v => v ? "R$ " + v : "sem preço"
        const porcento = v => v ? v + "%" : "sem sugestão"
        if ((antes.custo || "") !== agora.custo && agora.id !== "")
            lista.push({ nome: "Custo", antes: antes.custo ? "R$ " + antes.custo : "vazio",
                         depois: agora.custo ? "R$ " + agora.custo : "vazio", custo: true })
        for (const p of agora.precos) {
            const a = antes.precos.find(x => x.tabela === p.tabela)
            if (a && a.preco !== p.preco)
                lista.push({ nome: p.nome, antes: reais(a.preco), depois: reais(p.preco), custo: false })
            else if (a && agora.id === "" && a.lucro !== p.lucro)
                lista.push({ nome: "Lucro sugerido, " + p.nome, antes: porcento(a.lucro), depois: porcento(p.lucro), custo: true })
        }
        return lista
    }

    // Os preços gravados mudaram com a ficha aberta (outra tela, outro caixa, uma compra ou a volta à tabela): traz a
    // peça de agora e devolve à tela tudo o que a pessoa já tinha digitado.
    function trazerDeAgora() {
        const r = Api.chamar("produto_abrir", { id: ficha.id })
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            return false
        }
        const antes = fichaBase
        const retrato = coletarRetrato()
        preencher(r.dados)
        juntarPrecos(retrato.ficha, antes)
        // Onde os dois lados mudaram fica o que a pessoa digitou: ela está vendo e ainda vai salvar.
        const m = ServicosDaTela.mesclarRascunho(antes, retrato.ficha, fichaBase)
        // Os preços e o custo já estão na lista; os outros campos em que os dois mexeram entram nela agora.
        const texto = (k, v) => textoDoCampo(k, v).replace(/\n/g, "; ")
        precosQueMudaram = precosQueMudaram.concat((m ? m.conflitos : [])
            .filter(c => !["precos", "custo", "acompanha", "estadoPrecos"].includes(c.chave))
            .map(c => ({ nome: rotuloDoCampo(c.chave), antes: texto(c.chave, antes[c.chave]), depois: texto(c.chave, c.agora),
                         custo: false, outro: true })))
        restaurarRetrato(m ? Object.assign(retrato, { ficha: m.ficha }) : retrato)
        if (alterado)
            timerRascunho.restart()
        return true
    }

    // Peça nova: os preços vêm do lucro sugerido de quando a ficha abriu. Se as tabelas mudaram desde então, a pessoa vê
    // os preços de agora antes de salvar. `true`: algum preço ou lucro da tela mudou de valor (a mesma quantia escrita de
    // outro jeito não é mudança).
    function sugestaoMudou() {
        const r = Api.chamar("produto_novo")
        if (!r.ok || !r.dados || !Array.isArray(r.dados.precos))
            return false
        const naTela = () => linhasDePreco().map(l => ({ lucro: l.lucroTexto, preco: l.precoTexto }))
        const antes = naTela()
        precosGravados = r.dados.precos
        recalcularPrecos()
        return !comparacao.iguais(naTela(), antes, "")
    }

    // O interruptor "Acompanhar tabela principal". Enquanto a peça ainda acompanha no cadastro, ligar só devolve os
    // preços da tabela à ficha (desligar devolve o que foi digitado). Depois de salva sem acompanhar, ligar muda preços
    // já gravados: tem a prévia e a senha do gerente, e o resto da ficha não é gravado.
    function mudarAcompanha(ligar) {
        const linhas = linhasDePreco()
        if (ligar && descontoAntesDeDigitar !== null)
            descontoDaFicha = descontoAntesDeDigitar
        descontoAntesDeDigitar = null
        if (!ligar) {
            linhas.forEach(l => l.devolverDigitado())
            desligou = !linhas.some(l => l.digitado !== "")
        } else if (acompanhaGravado) {
            linhas.forEach(l => l.acompanharTabela())
            desligou = false
        } else if (!verCustos) {
            ServicosDaTela.avisar("Para voltar a acompanhar a tabela, peça para um gerente entrar e conferir os preços.", "info")
            return
        } else {
            // O rascunho não espera a conferência, que ocupa o núcleo por um instante.
            if (timerRascunho.running)
                guardarRascunhoAgora()
            const lembrar = []
            if (linhas.some(l => l.digitado !== ""))
                lembrar.push("O preço que você digitou nesta ficha e ainda não salvou dá lugar ao da tabela.")
            // A prévia é feita com o custo gravado.
            if (!comparacao.iguais(campoCusto.texto, custoGravado, "custo"))
                lembrar.push("O custo que você digitou continua na ficha. Os preços vão mudar com ele, e você confere antes de salvar.")
            conferirPrecos.acompanhar(ficha.id, lembrar.join("\n"), r => {
                // "acompanha": outra pessoa já religou; a ficha mostra como está agora.
                if (!r.ok && r.campo !== "acompanha") {
                    ServicosDaTela.avisar(r.erro, "erro")
                    return
                }
                linhas.forEach(l => l.acompanharTabela())
                if (!tela.trazerDeAgora())
                    return
                tela.precosQueMudaram = tela.precosQueMudaram.filter(x => x.custo || x.outro)
                ServicosDaTela.avisar("Pronto: os preços acompanham as tabelas.", "ok")
            })
            return
        }
        recalcularPrecos()
        conferirAcompanha()
        marcarAlterado()
    }
    readonly property var primeira: repPrecos.count > 0 ? repPrecos.itemAt(0)?.linha || null : null
    function linhasDePreco() {
        const linhas = []
        for (let i = 0; i < repPrecos.count; i++)
            linhas.push(repPrecos.itemAt(i).linha)
        return linhas
    }
    function conferirAcompanha() {
        acompanha = acompanhaGravado && !desligou && descontoAntesDeDigitar === null
                     && !linhasDePreco().some(l => l.digitado !== "")
    }
    function editarDesconto(texto) {
        if (acompanha || descontoAntesDeDigitar !== null) {
            if (comparacao.iguais(texto, descontoDaTabela, "descontoMaximo")) {
                if (descontoAntesDeDigitar !== null)
                    descontoDaFicha = descontoAntesDeDigitar
                descontoAntesDeDigitar = null
            } else {
                if (acompanha)
                    descontoAntesDeDigitar = descontoDaFicha
                descontoDaFicha = texto
            }
            conferirAcompanha()
        } else {
            descontoDaFicha = texto
        }
        marcarAlterado()
    }

    // T081 F5: o nome de cada campo do `coletar()` na escolha do rascunho, e o valor em texto.
    function rotuloDoCampo(k) {
        const nomes = {
            codigo: "Código", nome: "Nome", marca: "Marca", unidade: "Unidade", codigoBarras: "Código de barras",
            codigoOriginal: "Código original", categoria: "Categoria", ativo: "Ativo", custo: "Custo",
            precos: "Preços de venda", estoqueInicial: "Estoque", estoqueMinimo: "Estoque mínimo", local: "Local",
            ncm: "NCM", cest: "CEST", origem: "Origem", csosn: "CSOSN", monofasico: "Monofásico",
            anpCodigo: "Código ANP", anpDescricao: "Descrição ANP", tipo: "Tipo", variacao: "Variação",
            precoAberto: "Preço aberto", ofertaPreco: "Preço de oferta", ofertaAte: "Oferta até",
            fiscal: "Dados fiscais da nota", peso: "Peso", descontoMaximo: "Desconto máximo", comissao: "Comissão",
            observacoes: "Observações", aplicacoes: "Aplicações", equivalentes: "Equivalentes",
            codigosFornecedor: "Códigos nos fornecedores", gtins: "Códigos de barras extras", retirarBarras: "Códigos a retirar"
        }
        return nomes[k] || k
    }
    function textoDoCampo(k, v) {
        if (v === undefined || v === null || v === "")
            return "(vazio)"
        if (typeof v === "boolean")
            return v ? "Sim" : "Não"
        if (k === "precos" && Array.isArray(v))
            return v.filter(p => p.preco !== "").map(p => (p.nome || ("Tabela " + p.tabela)) + ": R$ " + p.preco).join("\n") || "(vazio)"
        if (k === "aplicacoes" && Array.isArray(v))
            return v.map(a => [a.montadora, a.modelo, a.motor].filter(x => x).join(" ")).join("\n") || "(vazio)"
        if (k === "equivalentes" && Array.isArray(v))
            return v.map(q => q.marca + " " + q.codigo).join("\n") || "(vazio)"
        if (k === "codigosFornecedor" && Array.isArray(v))
            return v.map(c => [c.fornecedor, c.detalhe, c.retirar ? "Retirar " + c.antes : c.codigo]
                         .filter(x => x).join(" · ")).join("\n") || "(vazio)"
        if (Array.isArray(v))
            return v.length ? v.join(", ") : "(vazio)"
        if (typeof v === "object")
            return "Versão " + (k === "fiscal" ? "dos dados fiscais" : "da lista")
        return String(v)
    }

    // Uma contagem ou unidade em curso precisa de cópia mesmo quando o cadastro está intacto.
    function estadoJanela() {
        return ajusteEstoque.campos || escolherUnidade.campos
    }
    function mudouJanelinha() {
        if (!carregando && trabalhoDesativadoId === "") timerRascunho.restart()
    }
    function sairDaJanelinha(painel, depois) {
        if (!painel.campos) return false
        const terminar = () => {
            if (painel === escolherUnidade) escolherUnidade.repor(null)
            if (depois) depois()
        }
        ServicosDaTela.confirmarDescarteOuAnotarNaJanelinha("Descartar alterações?",
            "Anote para continuar depois.", painel, () => {
                timerRascunho.stop()
                if (!alterado && rascunhoId) {
                    // Se o núcleo recusar o descarte, a pessoa continua com o que escreveu.
                    descartarRascunho(() => { terminar(); painel.close() })
                    return false
                }
                terminar()
                return true
            }, () => {
                if (!guardarRascunhoAgora(true)) return false
                // Outra edição da ficha não pode substituir a anotação guardada.
                rascunhoId = ""
                rascunhoStatus = ""
                chave = Api.novaChave()
                terminar()
                return true
            }, alterado)
        return true
    }
    function aoFecharJanelinha() {
        timerRascunho.stop()
        if (alterado) timerRascunho.restart()
    }
    function abrirAjuste(anterior) {
        // Uma venda em outro caixa pode ter mudado o saldo desde a abertura da ficha.
        const r = Api.chamar("produto_abrir", {id: ficha.id, contagem: true})
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        const atual = r.dados
        if (atual.apagada || atual.juntadaCom || atual.tipo === "servico" || atual.unidade !== ficha.unidade) {
            ServicosDaTela.avisar("A peça mudou em outro caixa. Confira o cadastro antes de ajustar.", "erro")
            return
        }
        ajusteEstoque.recontagem = !!atual.recontagem
        ajusteEstoque.abrirCom(ficha.id, atual.estoque, atual.unidade, anterior)
    }
    function reporJanela(est) {
        if (consulta) return
        if (est.qual === "ajuste" && !nova && !servico && !alterado && !ficha.juntadaCom)
            abrirAjuste(est)
        else if (est.qual === "unidade")
            escolherUnidade.abrirCom(unidade.texto, aberturaDasPecas(), est)
    }

    function coletarRetrato() {
        return {
            ficha: coletar(),
            descontoLocal: acompanha && descontoDaFicha !== descontoGravado ? descontoDaFicha : null,
            descontoAntesDeDigitar: descontoAntesDeDigitar,
            variacaoEmCurso: estadoVariacao(),
            janelinha: estadoJanela(),
            base: fichaBase,
            emOferta: emOferta.checked,
            blocoFiscal: blocoFiscal,
            mostrarOutros: mostrarOutros,
            vista: vista,
            posicoes: Object.assign({}, posicoes, {[vista]: rolagem.contentY}),
            rolagemY: rolagem.contentY,
            chave: chave
        }
    }

    function restaurarRetrato(est) {
        if (!est || typeof est !== "object")
            return
        if (typeof est.chave === "string" && est.chave !== "")
            chave = est.chave
        const f = est.ficha && typeof est.ficha === "object" ? est.ficha : est
        const idOriginal = ficha ? ficha.id : (f.id || "")
        const atualizadoOriginal = ficha ? (ficha.atualizadoEm || "") : ""
        const criadoOriginal = ficha ? (ficha.criadoEm || "") : ""
        const verCustosOriginal = ficha ? !!ficha.verCustos : true
        const mesclada = Object.assign({}, ficha || {}, f, {
            id: idOriginal,
            atualizadoEm: atualizadoOriginal,
            criadoEm: criadoOriginal,
            verCustos: verCustosOriginal
        })
        preencher(mesclada, true)
        if (acompanha && typeof est.descontoLocal === "string")
            descontoDaFicha = est.descontoLocal
        if (acompanhaGravado && !acompanha && typeof est.descontoAntesDeDigitar === "string") {
            descontoAntesDeDigitar = est.descontoAntesDeDigitar
            desligou = false
        }
        // A linha de preço em que ninguém mexeu segue o custo que a pessoa escreveu.
        recalcularPrecos()
        // Uma oferta recém-marcada ainda pode não ter preço.
        if (est.emOferta === true && f.ofertaPreco === "" && (!est.base || !est.base.ofertaPreco))
            emOferta.checked = true
        if (typeof est.blocoFiscal === "string" && est.blocoFiscal !== "")
            blocoFiscal = est.blocoFiscal
        if (["principal", "precos", "aplicacoes", "estoque", "fiscal"].includes(est.vista)) {
            mudarVista(servico && ["fiscal", "aplicacoes"].includes(est.vista) ? "principal" : est.vista)
            posicoes = Object.assign({}, est.posicoes || {})
        }
        if (typeof est.rolagemY === "number")
            Qt.callLater(() => { rolagem.contentY = Math.max(0, Math.min(est.rolagemY, Math.max(0, rolagem.contentHeight - rolagem.height))) })
        if (est.janelinha) Qt.callLater(tela.reporJanela, est.janelinha)
        if (est.variacaoEmCurso && !nova)
            Qt.callLater(tela.abrirVariacao,est.variacaoEmCurso)
        alterado = comparacao.mudou(dadosDaFicha())
    }

    // T081 F2: `anotar` vem do "Anotar" da janelinha de descartar; devolve true quando o núcleo guardou.
    function guardarRascunhoAgora(anotar) {
        timerRascunho.stop()
        if (escolhendoCusto)
            return false
        conferirAlteracao()
        if ((!alterado && !estadoJanela()) || carregando || trabalhoDesativadoId !== "")
            return false
        const tituloPeca = nome.texto.trim() !== "" ? nome.texto.trim()
                         : (ficha && ficha.nome ? ficha.nome : (servico ? "Novo serviço" : "Nova peça"))
        const r = Api.chamar("trabalho_guardar", {
            id: rascunhoId,
            tipo: "peca",
            alvoId: ficha && ficha.id ? ficha.id : "",
            camposOcultos: !verCustos,
            titulo: tituloPeca,
            estado: coletarRetrato(),
            baseAtualizadoEm: ficha && ficha.atualizadoEm ? ficha.atualizadoEm : "",
            chaveOperacao: painelVariacao.emCurso ? chaveVariacao : estadoJanela()?.chave || chave,
            anotar: anotar === true
        })
        return comparacao.anotarResposta(r)
    }

    function concluirRascunho() {
        timerRascunho.stop()
        if (trabalhoDesativadoId !== "") {
            ServicosDaTela.chamarGerente("trabalho_gerente_concluir", {
                id: trabalhoDesativadoId,
                motivo: "Ficha de peça salva pelo gerente"
            }, () => {})
            trabalhoDesativadoId = ""
        } else if (rascunhoId !== "") {
            Api.chamar("trabalho_concluir", {
                id: rascunhoId,
                tipo: "peca",
                alvoId: ficha && ficha.id ? ficha.id : ""
            })
        }
        rascunhoId = ""
        rascunhoStatus = ""
        rascunhoFalhou = false
    }

    function descartarRascunho(depois) {
        timerRascunho.stop()
        if (trabalhoDesativadoId !== "") {
            const desc = nome.texto.trim() || (ficha && ficha.nome ? ficha.nome : "Peça")
            ServicosDaTela.descartarTrabalhoDesativado(trabalhoDesativadoId, desc, () => {
                trabalhoDesativadoId = ""
                rascunhoId = ""
                rascunhoStatus = ""
                rascunhoFalhou = false
                if (depois)
                    depois()
            })
            return
        }
        if (rascunhoId !== "") {
            const resposta = Api.chamar("trabalho_descartar", { id: rascunhoId, motivo: "Descartado na ficha de peça" })
            if (!resposta.ok) {
                ServicosDaTela.avisar(resposta.erro || "Não foi possível descartar o rascunho.", "erro")
                return
            }
        }
        rascunhoId = ""
        rascunhoStatus = ""
        rascunhoFalhou = false
        if (depois)
            depois()
    }

    RascunhoDaTela.Relogio {
        id: timerRascunho
        onVez: tela.guardarRascunhoAgora()
    }

    function preencher(f, retomando) {
        const emCarga = carregando
        carregando = true
        custosSuspensos = false
        ficha = f
        preencherFornecedores(f.fornecedores || [], retomando ? f.codigosFornecedor : [])
        nome.texto = f.nome
        codigo.texto = f.codigo
        codigoBarras.texto = f.codigoBarras
        retirarBarras = retomando && Array.isArray(f.retirarBarras) ? f.retirarBarras.filter(c => barrasExtras.includes(c)) : []
        codigoOriginal.texto = f.codigoOriginal
        marca.texto = f.marca
        unidade.texto = f.unidade
        categoria.texto = f.categoria
        tipo = f.tipo || "produto"
        blocoFiscal = tipo === "servico" ? "servico" : "icms"
        variacao.texto = f.variacao
        precoAberto.checked = f.precoAberto
        emOferta.checked = f.ofertaPreco !== ""
        ofertaPreco.texto = f.ofertaPreco
        ofertaAte.texto = f.ofertaAte
        preencherFiscal(f.fiscal || {})
        ativo.checked = f.ativo
        campoCusto.texto = f.custo
        if (!retomando) {
            precosGravados = f.precos
            custoGravado = f.custo || ""
            descontoGravado = f.descontoMaximo || ""
            acompanhaGravado = f.acompanha !== false
            precosQueMudaram = []
        }
        descontoAntesDeDigitar = null
        acompanha = f.acompanha !== false
        desligou = acompanhaGravado && !acompanha && !f.precos.some(p => p.digitado)
        estadoPrecos = f.estadoPrecos || ""
        precos = f.precos
        estoqueInicial.texto = f.estoqueInicial
        estoqueMinimo.texto = f.estoqueMinimo
        local.texto = f.local
        ncm.texto = f.ncm
        cest.texto = f.cest
        origem.indice = f.origem
        csosn.indice = Math.max(0, (sugestoes.csosns || []).findIndex(c => c.valor === f.csosn))
        monofasico.checked = f.monofasico
        tributacao = f.tributacao
        anpCodigo.texto = f.anpCodigo
        anpDescricao.texto = f.anpDescricao
        peso.texto = f.peso
        descontoDaFicha = f.descontoMaximo || ""
        descontoMaximo.texto = acompanha ? descontoDaTabela : descontoDaFicha
        comissao.texto = f.comissao
        observacoes.texto = f.observacoes
        aplicacoes.clear()
        for (const a of f.aplicacoes)
            aplicacoes.append({ montadora: a.montadora, modelo: a.modelo, motor: a.motor, anoInicio: a.anoInicio, anoFim: a.anoFim, observacao: a.observacao })
        equivalentes.clear()
        for (const q of f.equivalentes)
            equivalentes.append({ marca: q.marca, codigo: q.codigo })
        limparErros()
        if (!retomando) {
            fichaBase = coletar()
            comparacao.fixar(dadosDaFicha())
            alterado = false
        }
        carregando = emCarga
    }

    function dadosDaFicha() {
        const f = coletar()
        // Escrever o mesmo preço de novo só muda a peça que acompanhava as tabelas, e isso `acompanha` já diz. Na que já
        // não acompanhava, nada fica por salvar.
        for (const p of f.precos)
            delete p.digitado
        const v = estadoVariacao()
        if (v) f.variacaoEmCurso = v
        return Object.assign(f, {emOferta: emOferta.checked})
    }

    function conferirAlteracao() {
        if (carregando) return
        if (estadoJanela())
            alterado = comparacao.mudou(dadosDaFicha())
        else
            comparacao.conferir(dadosDaFicha(), "peca", ficha ? ficha.id : "", trabalhoDesativadoId)
    }

    function coletar() {
        const listaPrecos = []
        for (let i = 0; i < repPrecos.count; i++) {
            const linha = repPrecos.itemAt(i).linha
            listaPrecos.push({ tabela: linha.tabela, nome: linha.nome || "", lucro: linha.campoLucro.texto, preco: linha.campoPreco.texto,
                              digitado: linha.digitado })
        }
        const listaAplicacoes = []
        for (let i = 0; i < aplicacoes.count; i++) {
            const a = aplicacoes.get(i)
            listaAplicacoes.push({ montadora: a.montadora, modelo: a.modelo, motor: a.motor, anoInicio: a.anoInicio, anoFim: a.anoFim, observacao: a.observacao })
        }
        const listaEquivalentes = []
        for (let i = 0; i < equivalentes.count; i++) {
            const q = equivalentes.get(i)
            listaEquivalentes.push({ marca: q.marca, codigo: q.codigo })
        }
        // NEW-B8B2-02 (0.9.18): só vai o fiscal do tipo escolhido. Serviço não
        // tem NCM, CEST, ANP, IPI nem combustível; produto não tem ISS. O que
        // foi digitado no outro tipo continua na tela (voltar o tipo antes de
        // salvar devolve tudo), mas não é conferido nem gravado.
        const deServico = tela.servico
        return {
            id: ficha ? ficha.id : "",
            codigo: codigo.texto,
            nome: nome.texto,
            marca: marca.texto,
            unidade: unidade.texto,
            codigoBarras: codigoBarras.texto,
            gtins: deServico || !ficha || !Array.isArray(ficha.gtins) ? [] : ficha.gtins,
            retirarBarras: retirarBarras,
            codigoOriginal: codigoOriginal.texto,
            categoria: categoria.texto,
            ativo: ativo.checked,
            custo: campoCusto.texto,
            precos: listaPrecos,
            acompanha: acompanha,
            estadoPrecos: estadoPrecos,
            estoqueInicial: estoqueInicial.texto,
            estoqueMinimo: estoqueMinimo.texto,
            local: local.texto,
            ncm: deServico ? "" : ncm.texto,
            cest: deServico ? "" : cest.texto,
            origem: Math.max(0, origem.indice),
            csosn: tela.csosnEscolhido(),
            monofasico: monofasico.checked,
            anpCodigo: deServico ? "" : anpCodigo.texto,
            anpDescricao: deServico ? "" : anpDescricao.texto,
            tipo: tela.tipo,
            variacao: variacao.texto,
            precoAberto: precoAberto.checked,
            ofertaPreco: emOferta.checked ? ofertaPreco.texto : "",
            ofertaAte: emOferta.checked ? ofertaAte.texto : "",
            fiscal: coletarFiscal(),
            peso: peso.texto,
            descontoMaximo: acompanha ? descontoGravado : descontoMaximo.texto,
            comissao: comissao.texto,
            observacoes: observacoes.texto,
            aplicacoes: listaAplicacoes,
            equivalentes: listaEquivalentes,
            codigosFornecedor: linhasPreenchidas().map(l => l.dados())
        }
    }

    // Campos do fiscal da nota: [campo, chave, bloco, lista?]. "marcar" = caixa
    // de marcar; "uf" = lista dos estados; outra lista = CSTs.
    function camposFiscais() {
        return [
            [ipiCst, "ipiCst", "ipi", "cstIpi"], [ipiAliquota, "ipiAliquota", "ipi"], [ipiValor, "ipiValor", "ipi"],
            [ipiEnquadramento, "ipiEnquadramento", "ipi"], [ipiSelo, "ipiSelo", "ipi"], [ipiSeloQuantidade, "ipiSeloQuantidade", "ipi"],
            [pisCst, "pisCst", "pis", "cstPis"], [pisAliquota, "pisAliquota", "pis"], [pisValor, "pisValor", "pis"],
            [cofinsCst, "cofinsCst", "pis", "cstPis"], [cofinsAliquota, "cofinsAliquota", "pis"], [cofinsValor, "cofinsValor", "pis"],
            [naturezaReceita, "naturezaReceita", "pis"],
            [glp, "glp", "combustivel"], [gnNacional, "gnNacional", "combustivel"], [gnImportado, "gnImportado", "combustivel"],
            [valorPartida, "valorPartida", "combustivel"], [codif, "codif", "combustivel"], [temperatura, "temperatura", "combustivel"],
            [importado, "importado", "combustivel", "marcar"], [ufOrigem, "ufOrigem", "combustivel", "uf"],
            [percentualOrigem, "percentualOrigem", "combustivel"], [cide, "cide", "combustivel"], [biodiesel, "biodiesel", "combustivel"],
            [servicoCodigo, "servicoCodigo", "servico"], [cnae, "cnae", "servico"], [nbs, "nbs", "servico"],
            [codigoMunicipio, "codigoMunicipio", "servico"], [issAliquota, "issAliquota", "servico"],
            [issExigibilidade, "issExigibilidade", "servico", "exigibilidades"], [incentivoFiscal, "incentivoFiscal", "servico", "marcar"],
            [servicoDescricao, "servicoDescricao", "servico"]
        ]
    }
    function ufsComVazio() {
        return [""].concat(sugestoes.ufs || [])
    }
    function preencherFiscal(fi) {
        for (const [c, k, , lista] of camposFiscais()) {
            if (lista === "marcar")
                c.checked = !!fi[k]
            else if (lista === "uf")
                c.indice = Math.max(0, ufsComVazio().indexOf(fi[k] || ""))
            else if (lista)
                c.indice = Math.max(0, (sugestoes[lista] || []).findIndex(x => x.valor === (fi[k] || (lista === "exigibilidades" ? "1" : ""))))
            else
                c.texto = fi[k] || ""
        }
    }
    // Os blocos do fiscal de cada tipo (as pílulas que a tela mostra).
    function blocosDoTipo() {
        return servico ? ["servico", "pis"] : ["icms", "pis", "ipi", "combustivel"]
    }
    function coletarFiscal() {
        const fi = {}
        const blocos = blocosDoTipo()
        for (const [c, k, bloco, lista] of camposFiscais()) {
            // NEW-B8B2-02: bloco de fora do tipo vai vazio (veja coletar()).
            if (blocos.indexOf(bloco) < 0)
                fi[k] = lista === "marcar" ? false : ""
            else if (lista === "marcar")
                fi[k] = c.checked
            else if (lista === "uf")
                fi[k] = ufsComVazio()[Math.max(0, c.indice)] || ""
            else if (lista) {
                const l = sugestoes[lista] || []
                fi[k] = c.indice >= 0 && c.indice < l.length ? l[c.indice].valor : ""
            } else
                fi[k] = c.texto
        }
        return fi
    }

    function estadoVariacao() {
        if (!painelVariacao.emCurso || (!varAtual.texto && !varNova.texto && !painelVariacao.conferindo)) return null
        return {atual:varAtual.texto, nova:varNova.texto, comissao:varTaxa.texto,
                origem:painelVariacao.origem, conferindo:painelVariacao.conferindo, chave:chaveVariacao}
    }
    function abrirVariacao(v) {
        if (!ficha || consulta) return
        if (!v && (nova || alterado)) {
            salveAntes("Salve as alterações antes.", tamanhoOuCor)
            return
        }
        chaveVariacao = v && v.chave || Api.novaChave()
        varAtual.texto = v && v.atual || ""
        varNova.texto = v && v.nova || ""
        varAtual.erro = ""
        varNova.erro = ""
        varTaxa.erro = ""
        painelVariacao.origem = ficha.comissao || ""
        varTaxa.texto = v && v.conferindo ? v.comissao : painelVariacao.origem
        painelVariacao.conferindo = !!(v && v.conferindo)
        painelVariacao.aviso = v && v.origem !== painelVariacao.origem ?
            "A taxa da peça mudou. Confira a comissão antes de salvar." : ""
        painelVariacao.emCurso = true
        painelVariacao.open()
    }
    function iluminarVariacao() {
        if (!painelVariacao.opened || !painelVariacao.conferindo) return
        ServicosDaTela.orientarVariacao(true)
        luzVariacao.destacar(varTaxa.caixaDaLuz, mioloDaVariacao.faltaAltura ? mioloDaVariacao : null, true, () => varTaxa.focarSempre(), [varTaxa])
    }
    function criarVariacao() {
        if (!painelVariacao.emCurso || painelVariacao.gravando) return
        varAtual.erro = ""
        varNova.erro = ""
        varTaxa.erro = ""
        if (!temGrade && !varAtual.texto.trim()) {
            varAtual.erro = "Preencha o tamanho ou a cor atual."
            varAtual.focarSempre()
            return
        }
        if (!varNova.texto.trim()) {
            varNova.erro = "Preencha o novo tamanho ou cor."
            varNova.focarSempre()
            return
        }
        if (!painelVariacao.conferindo) {
            painelVariacao.conferindo = true
            marcarAlterado()
            Qt.callLater(iluminarVariacao)
            return
        }
        painelVariacao.gravando = true
        const dados = {id:ficha.id, atual:varAtual.texto, nova:varNova.texto,
                       comissao:varTaxa.texto, comissaoOrigem:painelVariacao.origem, trabalhoId:rascunhoId}
        ServicosDaTela.chamarGerente("produto_variacao_criar", dados, r => {
            painelVariacao.gravando = false
            if (!r.ok) {
                if (r.campo === "atual") varAtual.erro = r.erro
                else if (r.campo === "nova") varNova.erro = r.erro
                else varTaxa.erro = r.erro
                return
            }
            painelVariacao.emCurso = false
            painelVariacao.close()
            concluirRascunho()
            ServicosDaTela.avisar("“" + r.dados.variacao + "” criado com código " + r.dados.codigo + ". Estoque começa em zero.", "ok")
            produtoId = ficha.id
            carregar()
        },chaveVariacao)
    }
    function abrirOutro(id) {
        if (id === ficha.id)
            return
        if (alterado) {
            ServicosDaTela.avisar("Salve as alterações antes de trocar de tamanho ou cor.", "info")
            return
        }
        painelVariacao.close()
        produtoId = id
        carregar()
    }

    function _numeroPositivo(texto, percentual) {
        return Sistema.conferir_campo(percentual ? "percentual_positivo" : "dinheiro_positivo", String(texto || ""))
    }

    function _precoTabela1Linha() {
        for (let i = 0; i < repPrecos.count; i++) {
            const linha = repPrecos.itemAt(i).linha
            if (linha && linha.tabela === 1)
                return linha
        }
        return null
    }

    // Onde a luz vai quando não falta mais nada: quem salva é a pessoa.
    readonly property Item botaoDeSalvar: salvarNoAlto
    // NCG-1 / NCG-2: lista de pendências de validação do formulário na ordem de preenchimento.
    function pendenciasDeValidacao() {
        const lista = []
        if (nome.texto.trim() === "") {
            lista.push({
                chave: "nome",
                item: nome,
                rolagem: rolagem,
                titulo: "Falta o nome da peça",
                texto: "Digite o nome da peça."
            })
        } else {
            nome.erro = ""
        }
        if (emOferta.checked && ofertaPreco.texto.trim() === "") {
            lista.push({
                chave: "ofertaPreco",
                item: ofertaPreco,
                rolagem: rolagem,
                titulo: "Falta o preço da oferta",
                texto: "Informe o preço da oferta ou desmarque “Em oferta”."
            })
        } else {
            ofertaPreco.erro = ""
        }
        const linha1 = _precoTabela1Linha()
        if (linha1) {
            const temPreco = _numeroPositivo(linha1.campoPreco.texto)
            const temLucroComCusto = _numeroPositivo(campoCusto.texto) && _numeroPositivo(linha1.campoLucro.texto, true)
            if (!precoAberto.checked && !temPreco && !temLucroComCusto) {
                lista.push({
                    chave: "preco1",
                    item: linha1.campoPreco,
                    rolagem: rolagem,
                    titulo: "Falta o preço de venda",
                    texto: "Informe o preço de revenda (ou marque \"preço na hora da venda\")."
                })
            } else {
                linha1.campoPreco.erro = ""
            }
        }
        // T087 (dono, 10/12): o código que não é GTIN não é mais recusado;
        // fica guardado, a busca acha a peça por ele e o selo
        // "Cód.não-GTIN" avisa. Na nota ele nunca sai como GTIN.
        codigoBarras.erro = ""
        if (!servico) {
            const digNcm = ncm.texto.replace(/\D/g, "")
            if (digNcm !== "" && digNcm.length !== 8) {
                lista.push({
                    chave: "ncm",
                    item: ncm,
                    rolagem: rolagem,
                    preparar: () => { blocoFiscal = "icms" },
                    titulo: "NCM incompleto",
                    texto: "O NCM tem 8 números (ex.: 8482.20.10)."
                })
            } else {
                ncm.erro = ""
            }
            const digCest = cest.texto.replace(/\D/g, "")
            if (digCest !== "" && digCest.length !== 7) {
                lista.push({
                    chave: "cest",
                    item: cest,
                    rolagem: rolagem,
                    preparar: () => { blocoFiscal = "icms" },
                    titulo: "CEST incompleto",
                    texto: "O CEST tem 7 números (ex.: 01.999.00)."
                })
            } else {
                cest.erro = ""
            }
        }
        for (const pendencia of lista) {
            const antes = pendencia.preparar
            pendencia.preparar = () => {
                mostrarCampo(pendencia.chave)
                if (antes) antes()
            }
        }
        return lista
    }

    function salvar() {
        limparErros()
        conferirAcessoAosCustos()
        if (escolhendoCusto)
            return
        if (custosSuspensos) {
            ServicosDaTela.avisar("A permissão da ficha mudou. Peça ao gerente para liberar a edição ou anote para continuar depois.", "erro")
            return
        }
        if (ServicosDaTela.iniciarValidacaoProgressiva(tela, tela.pendenciasDeValidacao))
            return
        const eraNova = nova
        if (eraNova && sugestaoMudou()) {
            marcarAlterado()
            if (vista !== "principal") mudarVista("precos")
            ServicosDaTela.avisar("Os preços mudaram enquanto a ficha estava aberta. Confira e salve de novo.", "erro")
            return
        }
        // D-09: mudar o preço de venda de uma peça cadastrada pede a senha
        // do gerente, para este salvar com estes dados (desconto na venda é
        // outra coisa).
        const pedido = coletar()
        if (servico) {
            if (pedido.codigosFornecedor.some(c => c.retirar || !c.antes || c.antes !== c.codigo)) {
                ServicosDaTela.avisar("Serviço não tem fornecedor. Volte a Produto para conferir os códigos que você digitou.", "erro")
                return
            }
            pedido.codigosFornecedor = []
        }
        if (!eraNova)
            pedido.codigoBarrasAntes = fichaBase.codigoBarras
        pedido.custosNaTela = verCustos
        pedido.precos.forEach((p, i) => p.digitado = repPrecos.itemAt(i).linha.digitadoAoSalvar())
        const antes = fichaBase
        const mexeuNosPrecos = pedido.acompanha !== acompanhaGravado || pedido.precos.some(p => p.digitado !== "")
                               || !comparacao.iguais(pedido.custo, custoGravado, "custo")
        pedido.trabalhoId = trabalhoDesativadoId || rascunhoId
        ServicosDaTela.chamarGerente("produto_salvar", pedido, r => {
            if (r.ok) {
                ServicosDaTela.encerrarValidacaoProgressiva(tela)
                tela.concluirRascunho()
                tela.chave = Api.novaChave()
                const s = Api.chamar("produto_sugestoes")
                if (s.ok)
                    sugestoes = s.dados
                preencher(r.dados)
                // Salvou outra coisa, e os preços que ficaram já não eram os que a ficha mostrava: a pessoa vê.
                if (!eraNova && !mexeuNosPrecos)
                    tela.precosQueMudaram = tela.oQueMudou(antes, fichaBase)
                produtoId = r.dados.id
                if (tela.precosQueMudaram.length && tela.vista !== "principal") tela.mudarVista("precos")
                if (tela.vista === "estoque") tela.lerMovimentos()
                if (tela.voltarDepoisDeSalvar) {
                    tela.voltarDepoisDeSalvar.forceActiveFocus(Qt.TabFocusReason)
                    tela.voltarDepoisDeSalvar = null
                }
                tela.salvouAqui = true
                guardaNovaPeca.restart()
                ServicosDaTela.avisar(eraNova ? (servico ? "Serviço cadastrado." : "Peça cadastrada.")
                              : tela.precosQueMudaram.length > 0
                              ? "Alterações salvas. Os preços já tinham mudado no cadastro: confira." : "Alterações salvas.", "ok")
                if (tela.voltarAoConcluir) {
                    if (eraNova && typeof tela.aoCadastrarNaOrdem === "function")
                        tela.aoCadastrarNaOrdem(r.dados.id)
                    tela.voltarAoConcluir = false
                    ServicosDaTela.voltar()
                }
            } else if (r.campo === "estadoPrecos" && !eraNova) {
                // Nada foi gravado: a ficha passa a mostrar os preços de agora, com tudo o que foi digitado.
                if (tela.trazerDeAgora()) {
                    if (tela.vista !== "principal") tela.mudarVista("precos")
                    ServicosDaTela.avisar(r.erro, "erro")
                }
            } else {
                mostrarErro(r.campo, r.erro)
            }
        }, chave)
    }

    function limparErros() {
        for (const c of [nome, codigo, codigoBarras, codigoOriginal, marca, unidade, categoria, campoCusto,
                         estoqueInicial, estoqueMinimo, local, ncm, cest, anpCodigo, anpDescricao,
                         peso, descontoMaximo, comissao, variacao, ofertaPreco, ofertaAte])
            c.erro = ""
        for (const [c, , , lista] of camposFiscais())
            if (lista !== "marcar")
                c.erro = ""
        observacoes.erro = ""
        origem.erro = ""
        csosn.erro = ""
        for (let i = 0; i < repPrecos.count; i++) {
            repPrecos.itemAt(i).linha.campoLucro.erro = ""
            repPrecos.itemAt(i).linha.campoPreco.erro = ""
        }
        for (let i = 0; i < repFornecedores.count; i++) {
            repFornecedores.itemAt(i).campoCodigo.erro = ""
            repFornecedores.itemAt(i).campoNome.erro = ""
        }
    }

    function mostrarErro(campo, mensagem) {
        if (campo) mostrarCampo(campo)
        const campos = {
            nome: nome, codigo: codigo, codigoBarras: codigoBarras, codigoOriginal: codigoOriginal,
            marca: marca, unidade: unidade, categoria: categoria, custo: campoCusto,
            estoqueInicial: estoqueInicial, estoqueMinimo: estoqueMinimo, local: local,
            ncm: ncm, cest: cest, anpCodigo: anpCodigo, anpDescricao: anpDescricao, origem: origem, csosn: csosn,
            peso: peso, descontoMaximo: descontoMaximo, comissao: comissao, observacoes: observacoes,
            variacao: variacao, ofertaPreco: ofertaPreco, ofertaAte: ofertaAte
        }
        let alvo = campo ? campos[campo] : null
        if (campo && campo.startsWith("fiscal.")) {
            const achado = camposFiscais().find(x => "fiscal." + x[1] === campo)
            if (achado) {
                blocoFiscal = achado[2]
                alvo = achado[0]
            }
        }
        if (campo === "anpCodigo" || campo === "anpDescricao")
            blocoFiscal = "combustivel"
        if (campo === "ncm" || campo === "cest" || campo === "origem" || campo === "csosn")
            blocoFiscal = "icms"
        // NEW-B8B2-02: um erro de bloco que este tipo não mostra (ex.: ICMS num
        // serviço) não abre um bloco sem pílula; fica no primeiro bloco do tipo
        // e o aviso abaixo diz o problema.
        if (blocosDoTipo().indexOf(blocoFiscal) < 0)
            blocoFiscal = blocosDoTipo()[0]
        if (!alvo && campo) {
            const p = campo.match(/^(preco|lucro)(\d)$/)
            const a = campo.match(/^aplicacoes\.(\d+)\.(\w+)$/)
            const e = campo.match(/^equivalentes\.(\d+)\.(\w+)$/)
            const cf = campo.match(/^codigosFornecedor\.(\d+)(\.nome)?$/)
            if (p) {
                const numero = parseInt(p[2])
                if (numero > 1)
                    mostrarOutros = true
                for (let i = 0; i < repPrecos.count; i++) {
                    const linha = repPrecos.itemAt(i).linha
                    if (linha.tabela === numero)
                        alvo = p[1] === "preco" ? linha.campoPreco : linha.campoLucro
                }
            } else if (a) {
                const linha = repAplicacoes.itemAt(parseInt(a[1]))
                if (linha) {
                    linha.editando = true
                    alvo = linha.campo(a[2])
                }
            } else if (e) {
                const linha = repEquivalentes.itemAt(parseInt(e[1]))
                if (linha)
                    alvo = linha.campo(e[2])
            } else if (cf) {
                const linha = linhasPreenchidas()[parseInt(cf[1])]
                if (linha)
                    alvo = cf[2] && !linha.gravada ? linha.campoNome : linha.campoCodigo
            }
        }
        if (alvo) {
            alvo.erro = mensagem
            ServicosDaTela.rolarAteCampo(rolagem, alvo, () => {
                if (typeof alvo.focar === "function")
                    alvo.focar()
            })
        }
        // O recado de um campo fica embaixo dele. Ao abismo vai só o que nenhum campo à vista mostra.
        if (!alvo || !alvo.visible)
            ServicosDaTela.avisar(mensagem, "erro")
    }

    function csosnEscolhido() {
        const lista = sugestoes.csosns || []
        return csosn.indice >= 0 && csosn.indice < lista.length ? lista[csosn.indice].valor : ""
    }

    // Recalcula CSOSN/CFOP quando muda o CEST ou o CSOSN escolhido.
    function atualizarTributacao() {
        const r = Api.chamar("fiscal_tributacao", { cest: cest.texto, csosn: csosnEscolhido() })
        if (r.ok)
            tributacao = r.dados
    }

    Timer {
        id: esperaFiscal
        interval: 300
        onTriggered: tela.atualizarTributacao()
    }

    function marcarAlterado() {
        if (!carregando) {
            conferirAlteracao()
            if (alterado || estadoJanela())
                timerRascunho.restart()
            else
                timerRascunho.stop()
            if (ServicosDaTela.disponivel)
                ServicosDaTela.reavaliarValidacaoProgressiva(tela)
        }
    }

    // 016 T075: a peça apagada abre só para consulta (o link da história); nada nela muda mais.
    readonly property bool apagada: !!ficha && !!ficha.apagada

    function apagar() {
        if (!ficha || !ficha.id)
            return
        const id = ficha.id
        // Outra venda ou um ajuste pode ter mudado o estoque desde a abertura.
        const leitura = Api.chamar("produto_abrir", { id: id })
        if (!leitura.ok || leitura.dados.apagada) {
            ServicosDaTela.avisar(leitura.ok ? "Esta peça já foi apagada." : leitura.erro, "erro")
            return
        }
        const atual = leitura.dados
        const nomePeca = atual.nome || "esta peça"
        const saldo = atual.tipo !== "servico" && atual.estoqueValor
            ? "Estoque atual de " + atual.estoque + " " + atual.unidade + ".\n\n" : ""
        ServicosDaTela.confirmar("Apagar " + nomePeca + "?",
                         saldo + "Ela some das listas, das buscas e do leitor. As vendas, compras e ordens de serviço que já "
                         + "têm ela continuam com o nome dela. Isto não se desfaz.",
                         "Apagar", () => {
            ServicosDaTela.chamarGerente("produto_apagar", { id: id, estoqueConferido: atual.estoque,
                                                      unidadeConferida: atual.unidade }, r => {
                if (!r.ok) {
                    ServicosDaTela.avisar(r.erro, "erro")
                    return
                }
                tela.concluirRascunho()
                ServicosDaTela.avisar("Peça " + r.dados.nome + " apagada.", "ok")
                ServicosDaTela.voltar()
            })
        }, "perigo")
    }

    function aoEsc() {
        if (this.vista && this.vista !== "principal") {
            const origem = vista === "precos" ? outrosPrecos : vista === "aplicacoes" ? verAplicacoes
                         : vista === "fiscal" ? conferirFiscal : verHistorico
            mudarVista("principal", origem)
            return
        }
        conferirAlteracao()
        if (trabalhoDesativadoId !== "") {
            const desc = nome.texto.trim() || (ficha && ficha.nome ? ficha.nome : "Peça")
            ServicosDaTela.confirmarSaidaTrabalhoDesativado(desc, () => ServicosDaTela.voltar())
        } else if (alterado)
            ServicosDaTela.confirmarDescarteOuAnotar("Descartar alterações?",
                                             "O que você mudou nesta peça ainda não foi salvo. Anotar guarda nos Rascunhos para terminar depois.",
                                             () => tela.descartarRascunho(() => ServicosDaTela.voltar()),
                                             () => tela.guardarRascunhoAgora(true))
        else
            ServicosDaTela.voltar()
    }

    function recalcularPrecos() {
        for (const l of linhasDePreco())
            l.seguirCusto(campoCusto.texto)
    }
    // O valor da tabela de uma linha: o gravado ou, na peça nova, o sugerido para o tipo escolhido.
    function linhaGravada(tabela) {
        const p = precosGravados.find(x => x.tabela === tabela) || {}
        return { lucro: (nova && servico ? p.lucroSugeridoServico : p.lucro) || "", preco: p.preco || "" }
    }

    function formatarCampo(campo, tipo) {
        const r = Api.chamar("numero_formatar", { tipo: tipo, texto: campo.texto })
        if (r.ok && r.dados.texto !== campo.texto)
            campo.texto = r.dados.texto
    }

    function dataHora(iso) {
        if (!iso)
            return ""
        return Qt.formatDateTime(new Date(iso), "dd/MM/yyyy 'às' HH:mm")
    }

    function adicionarAplicacao() {
        mudarVista("aplicacoes")
        aplicacoes.append({ montadora: "", modelo: "", motor: "", anoInicio: "", anoFim: "", observacao: "" })
        marcarAlterado()
        Qt.callLater(() => {
            const linha = repAplicacoes.itemAt(aplicacoes.count - 1)
            if (linha) {
                linha.focar()
                ServicosDaTela.rolarAteCampo(rolagem, linha)
            }
        })
    }

    function adicionarEquivalente() {
        mudarVista("aplicacoes")
        equivalentes.append({ marca: "", codigo: "" })
        marcarAlterado()
        Qt.callLater(() => {
            const linha = repEquivalentes.itemAt(equivalentes.count - 1)
            if (linha) {
                linha.focar()
                ServicosDaTela.rolarAteCampo(rolagem, linha)
            }
        })
    }

    ConferirPrecos { id: conferirPrecos }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active && !ServicosDaTela.temJanelinhaAberta && !tela.consulta
        // 016 T085 (dono, 10/12): "F2 só salvando"; o "Nova peça" é só o botão.
        onActivated: tela.salvar()
    }

    // 016 T085: troca esta ficha (já salva) por uma em branco; a seta continua voltando para onde ia.
    // Não troca logo depois de salvar (achado 2: duplo-clique ou Enter repetido no botão) nem com uma janelinha da
    // ficha aberta (achado 6: o que se digitava nela se perderia). Por 1 s: o bloqueio de clique da descida das telas
    // (o aviso "Alterações salvas." no alto, Main.cliqueDescartado) dura ~440 ms, e 700 ms foi pouco para um 2º clique
    // apressado no botão que desceu.
    function novaPeca() {
        if (!mostraNovaPeca || guardaNovaPeca.running
                || painelVariacao.opened || escolherUnidade.opened || ajusteEstoque.opened)
            return
        ServicosDaTela.substituir("TelaPeca", { produtoId: "" })
    }

    // ---------- Tela ----------

    // Título e ação do cartão dividem a linha só quando há espaço para os dois.
    component Bloco: SuperficieCartao {
        id: bloco
        property string titulo
        property string icone
        property string acao
        property string iconeAcao
        property bool podeAgir: true
        property alias rotuloDoTitulo: rotulo
        property alias botao: botao
        default property alias conteudo: coluna.data
        signal clicou()
        readonly property real preenchimento: tela.compacta ? Tema.e3 : Tema.fino ? Tema.e4 : Tema.medio || Tema.baixo ? Tema.e5 : Tema.e6
        implicitHeight: coluna.implicitHeight + 2 * preenchimento
        Layout.fillWidth: true
        Layout.alignment: Qt.AlignTop
        ColumnLayout {
            id: coluna
            x: bloco.preenchimento
            y: x
            width: bloco.width - x * 2
            spacing: tela.compacta ? Tema.e1 : Tema.e3
            GridLayout {
                columns: botao.visible && rotulo.implicitWidth + botao.implicitWidth + Tema.e3 > width ? 1 : 2
                Layout.fillWidth: true
                rowSpacing: Tema.e1
                columnSpacing: Tema.e2
                RowLayout {
                    spacing: Tema.e2
                    Layout.fillWidth: true
                    IconeCirculo {
                        visible: nome !== ""
                        nome: bloco.icone
                        tamanho: Tema.medida.subaba
                    }
                    Text {
                        id: rotulo
                        text: bloco.titulo
                        textFormat: Text.PlainText
                        font: Tema.letra.tituloCartao
                        color: Tema.tinta
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                }
                Botao {
                    id: botao
                    visible: bloco.acao !== ""
                    text: bloco.acao
                    enabled: bloco.podeAgir
                    icone: bloco.iconeAcao
                    pequeno: true
                    tipo: "secundario"
                    onClicked: bloco.clicou()
                }
            }
        }
    }
    component Campos: GridLayout {
        columns: Tema.fino ? 1 : 2
        uniformCellWidths: true
        columnSpacing: Tema.e4
        rowSpacing: Tema.e3
        Layout.fillWidth: true
    }
    // A ficha lê todos os editores ao salvar. O Repeater mantém até os que saíram da janela.
    component Quadro: Item {
        id: quadro
        default property alias conteudo: fileiras.data
        property alias spacing: fileiras.spacing
        property Item atual: null
        Layout.fillWidth: true
        implicitHeight: fileiras.implicitHeight
        ColumnLayout {
            id: fileiras
            width: quadro.width
            spacing: 0
        }
        function marcar(fileira) {
            if (fileira && fileira.index !== undefined) atual = fileira
        }
        Connections {
            target: ServicosDaTela
            function onActiveFocusItemChanged() {
                const foco = ServicosDaTela.activeFocusItem
                if (!foco || !quadro.visible || ServicosDaTela.temJanelinhaAberta)
                    return
                const p = foco.mapToItem(fileiras, foco.width / 2, foco.height / 2)
                if (fileiras.contains(p)) quadro.marcar(fileiras.childAt(p.x, p.y))
            }
        }
        HoverHandler {
            onPointChanged: if (hovered) quadro.marcar(fileiras.childAt(point.position.x, point.position.y))
        }
        Rectangle {
            visible: !!quadro.atual && quadro.atual.visible
            color: Tema.acao
            width: Tema.medida.trave
            height: quadro.atual?.height || 0
            y: quadro.atual?.y || 0
        }
    }

    component Lugar: ColumnLayout {
        Layout.fillWidth: true
        Layout.preferredWidth: 0
        Layout.alignment: Qt.AlignTop
    }

    readonly property real margemFicha: Math.max(Tema.medida.margem, (width - Tema.medida.ficha) / 2)
    ColumnLayout {
        anchors.fill: parent
        anchors.topMargin: Tema.fino ? Tema.e3 : Tema.medida.topo
        spacing: Tema.e1
        // O lugar do topo fixo; com `topoRola`, o mesmo topo passa para `lugarDoTopoNaRolagem`.
        Item {
            id: lugarDoTopoFixo
            visible: !tela.topoRola
            Layout.fillWidth: true
            // A ficha para no meio da janela larga; a seta e o título ficam no canto, como em todas as telas (D-V1).
            Layout.leftMargin: Tema.medida.margem
            Layout.rightMargin: Tema.medida.margem
            Layout.preferredHeight: cabecalhoDaPeca.implicitHeight
        }

        Cabecalho {
            id: cabecalhoDaPeca
            parent: tela.topoRola ? lugarDoTopoNaRolagem : lugarDoTopoFixo
            width: parent ? parent.width : 0
            sensivel: true
            titulo: tela.nova ? (tela.servico ? "Novo serviço" : "Nova peça") : tela.ficha.nome
            subtitulo: {
                if (!tela.ficha)
                    return ""
                if (tela.nova)
                    return "Preencha o nome e o preço. O resto pode ficar para depois."
                return [tela.ficha.codigo || "A definir", tela.ficha.marca, tela.ficha.unidade].filter(x => !!x).join(" · ")
            }
            Layout.fillWidth: true
            Rotulo {
                readonly property bool estadoDoTopo: true
                readonly property bool ehAviso: true
                ProtecaoAviso { visible: tela.rascunhoFalhou }
                visible: tela.alterado && tela.rascunhoStatus !== "" && tela.rascunhoStatus !== avisoDaEdicao.dito
                text: tela.rascunhoStatus
                color: tela.rascunhoFalhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: Tema.e2
            }
            Rotulo {
                readonly property bool estadoDoTopo: true
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                visible: tela.alterado && !avisoDaEdicao.noAbismo
                text: "Não salvo"
                color: Tema.vermelhoNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: Tema.e2
            }
            Botao {
                visible: !tela.nova && !tela.consulta && !tela.servico
                enabled: !tela.alterado
                motivoDesabilitado: "Salve para liberar"
                text: "Etiqueta"
                icone: "etiqueta"
                tipo: "secundario"
                onClicked: ServicosDaTela.abrir("TelaEtiquetas", { produtoId: tela.ficha.id })
            }
            // 016 T075 (pedido do dono, 09/12): a lixeira ao lado da Etiqueta, só na peça já salva e sem mudança.
            // 016 T084 (dono, 09/12): "só a lixeira é suficiente, assim o botão pode ser menor": sem texto, quadrado.
            Botao {
                objectName: "botaoApagarPeca"
                visible: !tela.nova && !tela.consulta
                enabled: !tela.alterado
                motivoDesabilitado: "Salve para liberar"
                icone: "lixeira"
                largura: altura
                leftPadding: 0
                rightPadding: 0
                Accessible.name: "Apagar a peça"
                tipo: "perigoSuave"
                onClicked: tela.apagar()
            }
            Botao {
                id: salvarNoAlto
                visible: !tela.consulta
                text: tela.mostraNovaPeca ? "Nova peça" : "Salvar"
                icone: tela.mostraNovaPeca ? "mais" : "check"
                // O F2 só salva (dono, 10/12): no "Nova peça" a dica não aparece.
                atalho: tela.mostraNovaPeca ? "" : "F2"
                onClicked: tela.mostraNovaPeca ? tela.novaPeca() : tela.salvar()
            }
        }

        Flickable {
            ArrastoLista {}
            id: rolagem
            objectName: "rolagemDaFicha"
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            contentWidth: width
            contentHeight: corpo.y + corpo.implicitHeight + Tema.e6
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            SeguirFoco { id: seguirFoco; rolagem: rolagem }

            // 016 T080: o lugar do topo quando ele rola junto (`tela.topoRola`).
            Item {
                id: lugarDoTopoNaRolagem
                visible: tela.topoRola
                x: margemFicha
                width: rolagem.width - 2 * x
                height: tela.topoRola ? cabecalhoDaPeca.implicitHeight : 0
            }


            ColumnLayout {
                id: corpo
                width: rolagem.width - 2 * tela.margemFicha
                x: tela.margemFicha
                y: lugarDoTopoNaRolagem.height + (tela.compacta ? Tema.e2 : Tema.e4)
                spacing: tela.vao

                GridLayout {
                    id: principal
                    visible: tela.vista === "principal"
                    Layout.fillWidth: true
                    columns: tela.duas ? 2 : 1
                    columnSpacing: tela.vao
                    rowSpacing: tela.vao
                    Bloco {
                        objectName: "cartaoPeca"
                        titulo: tela.servico ? "Serviço" : "Peça"
                        acao: tela.consulta ? "" : "Unidades"
                        onClicou: unidade.acionado()
                        Nota {
                            id: pecaApagada
                            readonly property bool ehAviso: true
                            ProtecaoAviso { parent: rolagem.contentItem; limite: pecaApagada }
                            objectName: "notaApagada"
                            visible: tela.apagada
                            text: "Esta peça foi apagada. Ela não aparece mais nas listas nem nas buscas, e nada nela "
                                  + "muda mais. As vendas, compras e ordens de serviço que já têm ela continuam com o nome dela."
                            font: Tema.letra.apoio
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }

                        // R13 (DP-42): a peça juntada em outra (não volta a ser usada) e as juntadas nesta.
                        Nota {
                            id: juncao
                            readonly property bool ehAviso: true
                            ProtecaoAviso { parent: rolagem.contentItem; limite: juncao }
                            objectName: "notaJuntada"
                            visible: !!tela.ficha && (!!tela.ficha.juntadaCom || (Array.isArray(tela.ficha.juntadas) && tela.ficha.juntadas.length > 0))
                            text: !tela.ficha ? ""
                                  : tela.ficha.juntadaCom
                                    ? "Esta peça foi juntada com " + tela.ficha.juntadaCom + " (era a mesma peça cadastrada duas vezes). "
                                      + "A venda, a compra e o estoque vão para a peça que ficou: para ajustar o estoque, conte na peça que ficou."
                                    : "Juntada com " + (tela.ficha.juntadas || []).join(", ") + ". O histórico inclui o delas."
                            font: Tema.letra.apoio
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }

                        Pilulas {
                            nome: "Tipo do cadastro"
                            enabled: !tela.consulta
                            modelo: [{ id: "produto", nome: "Produto" }, { id: "servico", nome: "Serviço (sem estoque)" }]
                            atual: tela.tipo
                            onEscolhido: (id) => {
                                if (id === tela.tipo)
                                    return
                                tela.tipo = id
                                tela.blocoFiscal = id === "servico" ? "servico" : "icms"
                                // Peça e serviço têm cada um o seu lucro sugerido.
                                if (tela.nova)
                                    tela.recalcularPrecos()
                                tela.marcarAlterado()
                            }
                        }
                        Campo {
                            id: nome
                            enabled: !tela.consulta
                            objectName: "nomePeca"
                            corretor: "produto_salvar"
                            participa: tela.visible
                            valorEnviado: d => d.nome
                            rotulo: tela.servico ? "Nome do serviço" : "Nome da peça"
                            dica: tela.servico ? "Ex.: Troca de óleo, instalação" : "Ex.: Rolamento roda traseira"
                            maximo: 120
                            tituloInteiro: true
                            Layout.fillWidth: true
                            onEditado: tela.marcarAlterado()
                        }
                        Campos {
                            Campo {
                                id: codigo
                                enabled: !tela.consulta
                                rotulo: "Código interno"
                                // Vazio: o Rustinho dá o código ao salvar, da faixa deste caixa.
                                dica: !tela.ficha ? "" : tela.nova
                                      ? (tela.ficha.codigoPrevisto ? "Automático: " + tela.ficha.codigoPrevisto : "Automático")
                                      : "A definir"
                                maximo: 60
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: codigoBarras
                                enabled: !tela.consulta
                                objectName: "campoCodigoBarras"
                                visible: !tela.servico
                                // Verde quando o código de barras confere (dígito final certo, 0.9.18).
                                conferir: "gtin"
                                rotulo: "Código de barras"
                                dica: tela.nova ? "Passe o leitor aqui" : "Sem GTIN"
                                // T087: aceita o código que não é GTIN (até 60, como o núcleo).
                                maximo: 60
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                            Lugar { id: unidadeServico; visible: tela.servico }
                        }
                        // T087: o código preenchido não é GTIN (dígito não confere,
                        // letras ou tamanho fora do padrão): fica guardado e a peça
                        // é achada por ele, mas não vai à nota como GTIN.
                        Balao {
                            id: indicadorGtin
                            readonly property bool ehAviso: true
                            ProtecaoAviso { parent: rolagem.contentItem; limite: indicadorGtin }
                            objectName: "naoGtinFicha"
                            readonly property bool manterLargura: true
                            readonly property string limpo: codigoBarras.texto.replace(/\s+/g, "")
                            // Revisão de 10/12: só com o campo fora do foco (a digitação não faz a pílula piscar nem empurrar
                            // o campo do lado). "789-1234567895" é GTIN: o núcleo guarda sem o traço (gtin::limpar_codigo_barras).
                            visible: !tela.servico && limpo !== "" && !codigoBarras.entrada.activeFocus
                                     && !codigoBarras.gtinValido(limpo)
                            texto: "Cód.não-GTIN"
                            verde: true
                            Layout.alignment: Qt.AlignRight
                        }
                        // Código a definir, ou código que também leva a outra peça.
                        Text {
                            id: codigoDaFicha
                            readonly property bool ehAviso: true
                            ProtecaoAviso { parent: rolagem.contentItem; limite: codigoDaFicha }
                            visible: !!tela.ficha && !!tela.ficha.codigoAviso
                            text: tela.ficha ? tela.ficha.codigoAviso : ""
                            textFormat: Text.PlainText
                            color: tela.ficha && tela.ficha.codigo && tela.ficha.codigoAviso ? Tema.vermelho : Tema.tintaSuave
                            font: Tema.letra.apoio
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }
                        Nota {
                            visible: !tela.servico && text !== ""
                            text: {
                                const f = tela.fichaBase
                                if (!f) return ""
                                const linhas = []
                                const sai = tela.retirarBarras.slice()
                                if (f.codigoBarras && codigoBarras.texto !== f.codigoBarras)
                                    linhas.push("Código anterior: " + f.codigoBarras)
                                if (f.gtins.length > 1 || (f.gtins.length && f.gtins[0].origem !== "manual")) {
                                    const origem = g => g.origem === "manual" ? "digitado"
                                        : g.origem.startsWith("cBarra") ? "próprio da nota" : "da nota"
                                    const tipo = g => g.tipo === "tributavel" ? "tributável" : "comercial"
                                    linhas.push(f.gtins.map(g => g.gtin + " (" + tipo(g) + ", " + origem(g) + ")").join("  ·  "))
                                }
                                if (sai.length)
                                    linhas.push("Retirar ao salvar: " + sai.join(", "))
                                return linhas.join("\n")
                            }
                            font: Tema.letra.apoio
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }
                        Pilulas {
                            id: extras
                            visible: !tela.servico && tela.barrasExtras.length > 1
                            pequenas: true
                            nome: "Outros códigos de barras"
                            modelo: tela.barrasExtras.map((c, i) => ({id: c, nome: c.length > 18 ? "Código " + (i + 1) : c}))
                            property string escolha: ""
                            onModeloChanged: escolha = ""
                            atual: escolha || tela.barrasExtras[0] || ""
                            onEscolhido: id => escolha = id
                        }
                        Marcar {
                            objectName: "retirarBarras"
                            visible: !tela.servico && extras.atual !== ""
                            Layout.fillWidth: true
                            text: "Retirar o código " + extras.atual + " ao salvar"
                            checked: tela.retirarBarras.includes(extras.atual)
                            onToggled: {
                                tela.retirarBarras = checked ? tela.retirarBarras.concat([extras.atual])
                                                           : tela.retirarBarras.filter(c => c !== extras.atual)
                                tela.marcarAlterado()
                            }
                        }
                        Campos {
                            visible: !tela.servico
                            Campo {
                                id: codigoOriginal
                                enabled: !tela.consulta
                                visible: !tela.servico
                                rotulo: "Código original / fabricante"
                                maximo: 60
                                Layout.fillWidth: true
                                dica: "Referência"
                                tituloInteiro: true
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: marca
                                enabled: !tela.consulta
                                corretor: "produto_salvar"
                                participa: tela.visible
                                valorEnviado: d => d.marca
                                visible: !tela.servico
                                rotulo: "Marca"
                                dica: "Pesquisar"
                                maximo: 60
                                sugestoes: tela.sugestoes.marcas
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                        }
                        Campos {
                            Lugar { id: unidadePeca; visible: !tela.servico }
                            Campo {
                                id: categoria
                                enabled: !tela.consulta
                                corretor: "produto_salvar"
                                participa: tela.visible
                                valorEnviado: d => d.categoria
                                rotulo: "Categoria"
                                dica: "Ex.: Freios, Suspensão"
                                maximo: 60
                                sugestoes: tela.sugestoes.categorias
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                            Lugar { id: precoServico; visible: tela.servico }
                        }
                        Lugar { id: limitesServico; visible: tela.servico }
                        RowLayout {
                            Layout.fillWidth: true
                            Marcar {
                                id: ativo
                                enabled: !tela.consulta
                                text: tela.servico ? "Serviço ativo" : "Peça ativa"
                                Accessible.description: "Aparece na busca e na venda"
                                onToggled: tela.marcarAlterado()
                            }
                            Item { Layout.fillWidth: true }
                            LinkAcao {
                                id: tamanhoOuCor
                                visible: !tela.servico && !tela.consulta
                                text: "Tamanho ou cor"
                                onClicked: tela.abrirVariacao()
                            }
                        }
                        Campo {
                            id: variacao
                            enabled: !tela.consulta
                            visible: tela.temGrade && !tela.servico
                            participa: tela.visible && tela.temGrade
                            corretor: "produto_salvar"
                            valorEnviado: d => d.variacao
                            rotulo: "Tamanho ou cor deste"
                            maximo: 30
                            Layout.fillWidth: true
                            onEditado: tela.marcarAlterado()
                        }
                        GridLayout {
                            columns: Tema.fino ? 1 : 2
                            rowSpacing: 0
                            Layout.topMargin: tela.compacta ? -Tema.e1 : -Tema.e3
                            Layout.fillWidth: true
                            LinkAcao {
                                id: verAplicacoes
                                visible: !tela.servico
                                text: "Aplicações e equivalências"
                                onClicked: tela.mudarVista("aplicacoes", cartaoAplicacoes.botao)
                            }
                            Nota {
                                visible: !tela.servico && (aplicacoes.count || equivalentes.count)
                                text: [aplicacoes.count ? aplicacoes.count + (aplicacoes.count === 1 ? " carro" : " carros") : "",
                                       equivalentes.count ? equivalentes.count + (equivalentes.count === 1 ? " equivalente" : " equivalentes") : ""]
                                      .filter(x => !!x).join(" · ")
                                font: Tema.letra.apoio
                                Layout.fillWidth: true
                            }
                            Lugar { id: atalhoServico; visible: tela.servico }
                        }
                        ColumnLayout {
                            visible: !tela.servico && (!tela.consulta || fornecedores.count)
                            Layout.fillWidth: true
                            spacing: Tema.e1
                            RowLayout {
                                Layout.fillWidth: true
                                Rotulo {
                                    text: "Código nos fornecedores"
                                    wrapMode: Text.Wrap
                                    elide: Text.ElideNone
                                    Layout.fillWidth: true
                                }
                                Botao {
                                    visible: !fornecedores.count && !tela.consulta
                                    objectName: visible ? "adicionarFornecedor" : ""
                                    text: "+"
                                    font: Tema.letra.tituloCartao
                                    Accessible.name: "Adicionar fornecedor"
                                    tipo: "secundario"
                                    onClicked: tela.adicionarFornecedor()
                                }
                            }
                            Nota {
                                visible: !repFornecedores.count
                                text: "Nenhum fornecedor ainda. O código entra sozinho quando uma compra desta peça é lançada."
                                Layout.fillWidth: true
                            }
                            Quadro {
                                id: quadroFornecedores
                                Repeater {
                                    id: repFornecedores
                                    model: fornecedores
                                    delegate: LinhaFornecedorPeca {
                                        id: linhaFornecedor
                                        enabled: !tela.consulta
                                        ultima: index === fornecedores.count - 1
                                        marcada: quadroFornecedores.atual === linhaFornecedor
                                        onEditado: tela.marcarAlterado()
                                        onAdicionar: tela.adicionarFornecedor()
                                        onRevelar: Qt.callLater(tela.revelarFornecedor, linhaFornecedor)
                                        onRemover: tela.tirarFornecedor(index)
                                        // O aviso do rascunho encurta a tela. SeguirFoco acompanha só o botão Desfazer.
                                        Connections {
                                            target: linhaFornecedor.comCursor ? rolagem : null
                                            function onHeightChanged() {
                                                const y = linhaFornecedor.mapToItem(rolagem, 0, 0).y
                                                if (y < rolagem.height && y + linhaFornecedor.height > 0)
                                                    linhaFornecedor.revelar()
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        Lugar { id: observacoesServico; visible: tela.servico }
                        Lugar { id: historicoServico; visible: tela.servico }
                    }
                    ColumnLayout {
                        id: direita
                        Layout.alignment: Qt.AlignTop
                        Layout.fillWidth: true
                        Layout.preferredWidth: tela.duas ? (principal.width - tela.vao) * (tela.servico ? 0.5 : 0.46) : 0
                        Layout.maximumWidth: tela.duas ? Layout.preferredWidth : Number.POSITIVE_INFINITY
                        Layout.minimumWidth: tela.duas ? Layout.preferredWidth : 0
                        spacing: tela.vao

                        Bloco {
                            id: resumoPrecos
                            objectName: "resumoPrecos"
                            visible: !tela.servico
                            titulo: "Preços"
                            icone: "etiqueta"
                            Campos {
                                columns: !tela.comLucro || Tema.fino || (tela.primeira && tela.primeira.precoPede > (width - 2 * columnSpacing) / 3) ? 1 : 3
                                Lugar { id: custoPrincipal; visible: tela.comLucro }
                                Lugar { id: lucroPrincipal; visible: tela.comLucro }
                                Lugar { id: precoPrincipal }
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                Lugar { id: atalhoPeca }
                                Text {
                                    visible: !tela.acompanha
                                    text: "✎ Preço mudado à mão"
                                    font: Tema.letra.apoio
                                    color: Tema.tintaSuave
                                    wrapMode: Text.Wrap
                                    Layout.maximumWidth: resumoPrecos.width / 2
                                }
                            }
                            Nota {
                                visible: !tela.verCustos
                                // 016 T084 M2 (dono, 09/12): sem falar de custo nem de lucro, que o cliente lê do balcão.
                                text: "Mudar o preço de venda de uma peça já cadastrada pede a senha do gerente."
                                font: Tema.letra.apoio
                                Layout.fillWidth: true
                            }
                            // 016 T084 (dono, 09/12): sem a pista "Há valores escondidos pelo olho". O olho deixa a tela
                            // discreta diante do cliente, que não pode perceber que há custo e lucro escondidos.
                            Nota {
                                visible: !tela.verCustos && !tela.nova && tela.acompanhaGravado && !tela.acompanha
                                text: "Para desfazer, abra Outros preços e ligue Acompanhar tabela principal."
                                font: Tema.letra.apoio
                                Layout.fillWidth: true
                            }
                            Lugar { id: avisoPrincipal; visible: notaPrecosMudaram.linhas.length > 0 }
                        }
                        Lugar { id: estoquePrincipal; visible: !tela.servico }
                        Bloco {
                            objectName: "resumoFiscal"
                            visible: !tela.servico
                            titulo: "Fiscal"
                            icone: "nota"
                            RowLayout {
                                Layout.fillWidth: true
                                Nota {
                                    text: "NCM, CEST e tributação"
                                    font: Tema.letra.corpo
                                    Layout.fillWidth: true
                                }
                                LinkAcao {
                                    id: conferirFiscal
                                    text: "Conferir"
                                    onClicked: tela.mudarVista("fiscal", impostos)
                                }
                            }
                        }
                        Lugar { id: fiscalServico; visible: tela.servico }
                    }
                }
                Campo {
                    id: unidade
                    enabled: !tela.consulta
                    objectName: "campoUnidade"
                    rotulo: "Unidade"
                    maximo: 6
                    maiusculas: true
                    sugestoes: tela.sugestoes.unidades
                    acao: "baixo"
                    parent: tela.servico ? unidadeServico : unidadePeca
                    Layout.fillWidth: true
                    Keys.onDownPressed: acionado()
                    onEditado: tela.marcarAlterado()
                    onAcionado: escolherUnidade.abrirCom(unidade.texto, tela.aberturaDasPecas())
                }
                LinkAcao {
                    id: outrosPrecos
                    parent: tela.servico ? atalhoServico : atalhoPeca
                    text: "Outros preços"
                    onClicked: tela.mudarVista("precos", tela.comLucro ? campoCusto.entrada : tela.primeira?.campoPreco.entrada)
                }
                Lugar {
                    id: fiscalPeca
                    visible: tela.vista === "fiscal"
                }
                    Faixa {
                        parent: tela.servico ? fiscalServico : fiscalPeca
                        enabled: !tela.consulta
                        titulo: "Fiscal"
                        subtitulo: "para a nota"
                        Layout.fillWidth: true

                        Pilulas {
                            id: impostos
                            nome: "Imposto"
                            pequenas: true
                            modelo: tela.servico
                                    ? [{ id: "servico", nome: "ISS" }, { id: "pis", nome: "PIS/Cofins" }]
                                    : [{ id: "icms", nome: "ICMS" }, { id: "pis", nome: "PIS/Cofins" }, { id: "ipi", nome: "IPI" },
                                       { id: "combustivel", nome: "Combustível" }]
                            atual: tela.blocoFiscal
                            onEscolhido: (id) => { tela.blocoFiscal = id; if (tela.alterado) timerRascunho.restart() }
                        }

                        // ---------- ICMS ----------
                        ColumnLayout {
                            visible: tela.blocoFiscal === "icms"
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Linha {
                                spacing: Tema.e3
                                Layout.fillWidth: true
                                Campo {
                                    id: ncm
                                    objectName: "campoNcm"
                                    rotulo: "NCM"
                                    dica: "8 números"
                                    maximo: 12
                                    Layout.fillWidth: true
                                    onEditado: tela.marcarAlterado()
                                }
                                Campo {
                                    id: cest
                                    rotulo: "CEST"
                                    dica: "7 números"
                                    maximo: 10
                                    Layout.fillWidth: true
                                    onEditado: {
                                        tela.marcarAlterado()
                                        esperaFiscal.restart()
                                    }
                                }
                            }
                            Selecao {
                                id: origem
                                rotulo: "Origem da mercadoria"
                                modelo: tela.sugestoes.origens
                                Layout.fillWidth: true
                                onEscolhido: tela.marcarAlterado()
                            }
                            Selecao {
                                id: csosn
                                rotulo: "CSOSN na venda"
                                modelo: (tela.sugestoes.csosns || []).map(c => c.texto)
                                Layout.fillWidth: true
                                onEscolhido: {
                                    tela.marcarAlterado()
                                    tela.atualizarTributacao()
                                }
                            }
                            SuperficieCartao {
                                id: quadroFiscal
                                readonly property bool ehAviso: true
                                ProtecaoAviso { parent: rolagem.contentItem; limite: quadroFiscal; visible: quadroFiscal.visible && !!tela.tributacao && tela.tributacao.alerta !== '' }
                                visible: !!tela.tributacao
                                radius: Tema.raioCampo
                                color: Tema.cartaoDestaque
                                implicitHeight: textoFiscal.implicitHeight + 2 * textoFiscal.y
                                Layout.fillWidth: true
                                ColumnLayout {
                                    id: textoFiscal
                                    x: Tema.e3
                                    y: Tema.e3
                                    width: parent.width - 2 * x
                                    spacing: Tema.e1
                                    Text {
                                        // C-M7 da R1: sem regra, o CSOSN e o CFOP ficam a definir (o Rustinho não presume).
                                        text: !tela.tributacao ? ""
                                              : !tela.tributacao.decidido ? "Venda no estado: CSOSN e CFOP a definir (com o contador)"
                                              : "Venda no estado: CSOSN " + tela.tributacao.csosn + " · CFOP " + tela.tributacao.cfop
                                                + (tela.tributacao.automatico ? "  (automático)" : "")
                                        textFormat: Text.PlainText
                                        color: Tema.tinta
                                        font: Tema.letra.rotulo
                                        wrapMode: Text.WordWrap
                                        Layout.fillWidth: true
                                    }
                                    Nota {
                                        text: tela.tributacao ? (tela.tributacao.alerta !== "" ? tela.tributacao.alerta : tela.tributacao.explicacao) : ""
                                        color: tela.tributacao && tela.tributacao.alerta !== "" ? Tema.vermelho : Tema.tintaSuave
                                        font.pixelSize: Tema.letra.apoio.pixelSize
                                        Layout.fillWidth: true
                                    }
                                }
                            }
                        }

                        // ---------- PIS e Cofins ----------
                        ColumnLayout {
                            visible: tela.blocoFiscal === "pis"
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Marcar {
                                id: monofasico
                                text: "PIS/Cofins monofásico (a receita sai separada no Simples)"
                                Layout.fillWidth: true
                                onToggled: tela.marcarAlterado()
                            }
                            Selecao {
                                id: pisCst
                                rotulo: "CST do PIS"
                                modelo: (tela.sugestoes.cstPis || []).map(c => c.texto)
                                Layout.fillWidth: true
                                onEscolhido: tela.marcarAlterado()
                            }
                            Linha {
                                spacing: Tema.e3
                                Layout.fillWidth: true
                                CampoNumero { id: pisAliquota; rotulo: "PIS"; sufixo: "%"; tipoNumero: "percentual"; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: pisValor; rotulo: "PIS por unidade"; prefixo: "R$"; tipoNumero: "dinheiro"; onEditado: tela.marcarAlterado() }
                            }
                            Selecao {
                                id: cofinsCst
                                rotulo: "CST da Cofins"
                                modelo: (tela.sugestoes.cstPis || []).map(c => c.texto)
                                Layout.fillWidth: true
                                onEscolhido: tela.marcarAlterado()
                            }
                            Linha {
                                spacing: Tema.e3
                                Layout.fillWidth: true
                                CampoNumero { id: cofinsAliquota; rotulo: "Cofins"; sufixo: "%"; tipoNumero: "percentual"; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: cofinsValor; rotulo: "Cofins por unidade"; prefixo: "R$"; tipoNumero: "dinheiro"; onEditado: tela.marcarAlterado() }
                            }
                            CampoNumero { id: naturezaReceita; rotulo: "Natureza da receita"; dica: "3 números"; tipoNumero: ""; onEditado: tela.marcarAlterado() }
                        }

                        // ---------- IPI ----------
                        ColumnLayout {
                            visible: tela.blocoFiscal === "ipi"
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Nota {
                                text: "Só para quem fabrica ou importa. Loja de revenda normalmente deixa “Sem IPI”."
                                font.pixelSize: Tema.letra.apoio.pixelSize
                                Layout.fillWidth: true
                            }
                            Selecao {
                                id: ipiCst
                                rotulo: "CST do IPI"
                                modelo: (tela.sugestoes.cstIpi || []).map(c => c.texto)
                                Layout.fillWidth: true
                                onEscolhido: tela.marcarAlterado()
                            }
                            Linha {
                                spacing: Tema.e3
                                Layout.fillWidth: true
                                CampoNumero { id: ipiAliquota; rotulo: "IPI"; sufixo: "%"; tipoNumero: "percentual"; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: ipiValor; rotulo: "Ou valor fixo"; prefixo: "R$"; tipoNumero: "dinheiro"; onEditado: tela.marcarAlterado() }
                            }
                            Linha {
                                spacing: Tema.e3
                                Layout.fillWidth: true
                                CampoNumero { id: ipiEnquadramento; rotulo: "Enquadramento"; dica: "Ex.: 999"; tipoNumero: ""; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: ipiSelo; rotulo: "Selo"; numerico: false; tipoNumero: ""; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: ipiSeloQuantidade; rotulo: "Qtde. de selos"; tipoNumero: ""; onEditado: tela.marcarAlterado() }
                            }
                        }

                        // ---------- Combustível e lubrificante ----------
                        ColumnLayout {
                            visible: tela.blocoFiscal === "combustivel"
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Nota {
                                text: "Para óleo, lubrificante e combustível (a nota pede o código ANP)."
                                font.pixelSize: Tema.letra.apoio.pixelSize
                                Layout.fillWidth: true
                            }
                            Campo {
                                id: anpCodigo
                                rotulo: "Código ANP"
                                dica: "9 números"
                                maximo: 12
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: anpDescricao
                                rotulo: "Descrição conforme a ANP"
                                maximo: 95
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                            Linha {
                                spacing: Tema.e3
                                Layout.fillWidth: true
                                CampoNumero { id: glp; rotulo: "GLP"; sufixo: "%"; tipoNumero: "percentual"; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: gnNacional; rotulo: "Gás natural"; sufixo: "%"; tipoNumero: "percentual"; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: gnImportado; rotulo: "GN importado"; sufixo: "%"; tipoNumero: "percentual"; onEditado: tela.marcarAlterado() }
                            }
                            Linha {
                                spacing: Tema.e3
                                Layout.fillWidth: true
                                CampoNumero { id: valorPartida; rotulo: "Valor da partida"; prefixo: "R$"; tipoNumero: "dinheiro"; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: codif; rotulo: "CODIF"; tipoNumero: ""; onEditado: tela.marcarAlterado() }
                            }
                            Linha {
                                spacing: Tema.e3
                                Layout.fillWidth: true
                                CampoNumero { id: temperatura; rotulo: "Qtde. temp. ambiente"; tipoNumero: "quantidade"; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: biodiesel; rotulo: "Mistura de biodiesel"; sufixo: "%"; tipoNumero: "percentual"; onEditado: tela.marcarAlterado() }
                            }
                            Linha {
                                spacing: Tema.e3
                                Layout.fillWidth: true
                                CampoNumero { id: cide; rotulo: "CIDE por unidade"; prefixo: "R$"; tipoNumero: "dinheiro"; onEditado: tela.marcarAlterado() }
                                Item { Layout.fillWidth: true }
                            }
                            Rotulo { text: "Origem do combustível"; Layout.topMargin: Tema.e1 / 2 }
                            Marcar {
                                id: importado
                                text: "Importado"
                                onToggled: tela.marcarAlterado()
                            }
                            Linha {
                                spacing: Tema.e3
                                Layout.fillWidth: true
                                Selecao {
                                    id: ufOrigem
                                    rotulo: "Estado de origem"
                                    modelo: tela.ufsComVazio().map(u => u === "" ? "—" : u)
                                    Layout.fillWidth: true
                                    onEscolhido: tela.marcarAlterado()
                                }
                                CampoNumero { id: percentualOrigem; rotulo: "Percentual originário"; sufixo: "%"; tipoNumero: "percentual"; onEditado: tela.marcarAlterado() }
                            }
                        }

                        // ---------- Serviço (ISS) ----------
                        ColumnLayout {
                            visible: tela.blocoFiscal === "servico"
                            spacing: Tema.e3
                            Layout.fillWidth: true
                            Linha {
                                spacing: Tema.e3
                                Layout.fillWidth: true
                                CampoNumero { id: servicoCodigo; rotulo: "Código do serviço"; dica: "Ex.: 14.01"; numerico: false; tipoNumero: ""; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: cnae; rotulo: "CNAE"; dica: "7 números"; tipoNumero: ""; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: issAliquota; rotulo: "ISS"; sufixo: "%"; tipoNumero: "percentual"; onEditado: tela.marcarAlterado() }
                            }
                            Linha {
                                spacing: Tema.e3
                                Layout.fillWidth: true
                                CampoNumero { id: codigoMunicipio; rotulo: "Código no município"; numerico: false; tipoNumero: ""; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: nbs; rotulo: "NBS"; dica: "9 números"; tipoNumero: ""; onEditado: tela.marcarAlterado() }
                            }
                            Selecao {
                                id: issExigibilidade
                                rotulo: "Exigibilidade do ISS"
                                modelo: (tela.sugestoes.exigibilidades || []).map(c => c.texto)
                                Layout.fillWidth: true
                                onEscolhido: tela.marcarAlterado()
                            }
                            Marcar {
                                id: incentivoFiscal
                                text: "Incentivo fiscal"
                                onToggled: tela.marcarAlterado()
                            }
                            AreaTexto {
                                id: servicoDescricao
                                rotulo: "Descrição do serviço (vai na nota)"
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                        }
                    }

                ColumnLayout {
                    visible: tela.vista === "aplicacoes"
                    spacing: tela.vao
                    Layout.fillWidth: true
                    Bloco {
                        id: cartaoAplicacoes
                        objectName: "cartaoAplicacoes"
                        titulo: "Aplicações"
                        acao: tela.consulta ? "" : "Adicionar carro"
                        iconeAcao: "mais"
                        onClicou: tela.adicionarAplicacao()
                        Quadro {
                            id: quadroAplicacoes
                            visible: aplicacoes.count > 0
                            CabecalhoLista {
                                Layout.fillWidth: true
                                colunasDaLista: [{titulo: "Montadora"}, {titulo: "Modelo"}, {titulo: "Motor"},
                                    {titulo: "Ano de", largura: Tema.medida.linhaDupla}, {titulo: "Até", largura: Tema.medida.linhaDupla},
                                    {titulo: "", largura: Tema.medida.alvo}]
                            }
                            Repeater {
                                id: repAplicacoes
                                model: aplicacoes
                                delegate: LinhaAplicacao {
                                    id: aplicacaoDaVez
                                    marcada: quadroAplicacoes.atual === aplicacaoDaVez
                                    enabled: !tela.consulta
                                    participa: tela.visible && !tela.servico
                                    onMais: if (index === aplicacoes.count - 1) tela.adicionarAplicacao()
                                    onAndar: passo => {
                                        const outra = repAplicacoes.itemAt(index + passo)
                                        if (outra) outra.selecionar()
                                    }
                                    Layout.fillWidth: true
                                    sugestoesMontadora: tela.sugestoes.montadoras
                                    sugestoesModelo: tela.sugestoes.modelos
                                    onMudou: (campo, valor) => {
                                        aplicacoes.setProperty(index, campo, valor)
                                        tela.marcarAlterado()
                                    }
                                    onRemover: {
                                        aplicacoes.remove(index)
                                        tela.marcarAlterado()
                                    }
                                }
                            }
                        }
                        Nota {
                            visible: aplicacoes.count === 0
                            text: "Nenhum carro ainda. A busca do balcão usa esta lista: quem digitar “pastilha gol 2015” acha a peça."
                            Layout.fillWidth: true
                        }
                    }
                    GridLayout {
                        columns: tela.duas ? 2 : 1
                        uniformCellWidths: true
                        rowSpacing: tela.vao
                        columnSpacing: tela.vao
                        Layout.fillWidth: true
                        Bloco {
                            objectName: "cartaoEquivalencias"
                            titulo: "Equivalências"
                            acao: tela.consulta ? "" : "Adicionar equivalente"
                            iconeAcao: "mais"
                            onClicou: tela.adicionarEquivalente()
                            Quadro {
                                id: quadroEquivalentes
                                visible: repEquivalentes.count > 0
                                spacing: Tema.e3
                                Repeater {
                                    id: repEquivalentes
                                    model: equivalentes
                                    delegate: LinhaEquivalente {
                                        enabled: !tela.consulta
                                        participa: tela.visible && !tela.servico
                                        Layout.fillWidth: true
                                        sugestoesMarca: tela.sugestoes.marcas
                                        onMudou: (campo, valor) => {
                                            equivalentes.setProperty(index, campo, valor)
                                            tela.marcarAlterado()
                                        }
                                        onRemover: {
                                            equivalentes.remove(index)
                                            tela.marcarAlterado()
                                        }
                                    }
                                }
                            }
                            Nota {
                                visible: equivalentes.count === 0
                                text: "Ex.: SKF BR-32206 para um rolamento FAG 32206A. A busca acha a peça por qualquer um desses códigos."
                                Layout.fillWidth: true
                            }
                        }
                        Bloco {
                            titulo: "Mais detalhes"
                            acao: "Histórico"
                            onClicou: tela.mudarVista("estoque", listaHistorico)
                            Lugar { id: limitesDetalhes }
                            Lugar { id: observacoesDetalhes }
                        }
                    }
                }
                Campos {
                    parent: tela.vista === "precos" ? limitesPrecos : tela.servico ? limitesServico : limitesDetalhes
                    enabled: !tela.consulta
                    columns: Tema.fino ? 1 : tela.vista === "aplicacoes" ? 3 : 2
                    Campo {
                        id: peso
                        visible: tela.vista === "aplicacoes"
                        rotulo: "Peso"
                        sufixo: "kg"
                        numerico: true
                        maximo: 12
                        Layout.fillWidth: true
                        onEditado: tela.marcarAlterado()
                        onSaiu: tela.formatarCampo(peso, "quantidade")
                    }
                    Campo {
                        id: descontoMaximo
                        rotulo: "Desconto máximo"
                        sufixo: "%"
                        numerico: true
                        maximo: 8
                        Layout.fillWidth: true
                        // Os títulos dos três aparecem inteiros também na coluna mais estreita.
                        tituloInteiro: true
                        onEditado: tela.editarDesconto(texto)
                        onSaiu: {
                            tela.formatarCampo(descontoMaximo, "percentual")
                            if (!tela.acompanha)
                                tela.descontoDaFicha = texto
                        }
                    }
                    Campo {
                        id: comissao
                        grupoPrivado: "comissao"
                        rotulo: "Comissão do vendedor"
                        sufixo: "%"
                        numerico: true
                        maximo: 8
                        Layout.fillWidth: true
                        tituloInteiro: true
                        onEditado: tela.marcarAlterado()
                        onSaiu: tela.formatarCampo(comissao, "percentual")
                    }
                }
                AreaTexto {
                    id: observacoes
                    parent: tela.servico ? observacoesServico : observacoesDetalhes
                    enabled: !tela.consulta
                    participa: tela.visible
                    corretor: "produto_salvar"
                    valorEnviado: d => d.observacoes
                    rotulo: "Observações"
                    dica: "Ex.: vem em par; conferir lado antes de vender"
                    Layout.fillWidth: true
                    onEditado: tela.marcarAlterado()
                }

                GridLayout {
                    id: vistaPrecos
                    visible: tela.vista === "precos"
                    columns: tela.duas ? 2 : 1
                    columnSpacing: tela.vao
                    rowSpacing: tela.vao
                    Layout.fillWidth: true
                    Bloco {
                        id: precosDaPeca
                        objectName: "cartaoTabelas"
                        titulo: "Tabelas de preço"
                        acao: tela.consulta ? "" : "Configurar"
                        onClicou: tela.configurarPrecos()
                        Lugar { id: custoTabela; visible: tela.comLucro }
                        Quadro {
                            id: quadroPrecos
                            spacing: 0
                            Layout.fillWidth: true
                            readonly property real valor: Math.floor((width - 2 * Tema.medida.folgaLinha - 2 * Tema.medida.vaoLinha) / 3)
                            CabecalhoLista {
                                Layout.fillWidth: true
                                colunasDaLista: [{titulo: "Tabela"}].concat(tela.comLucro ?
                                    [{titulo: "Lucro sobre o custo", largura: quadroPrecos.valor, direita:true}] : [],
                                    [{titulo: "Preço", largura: quadroPrecos.valor, direita:true}])
                            }
                            Repeater {
                                id: repPrecos
                                model: tela.precos
                                delegate: Rectangle {
                                    id: faixaPreco
                                    required property var modelData
                                    required property int index
                                    property alias linha: editor
                                    color: quadroPrecos.atual === faixaPreco ? Tema.selecao : index % 2 ? Tema.zebra : Tema.cartao
                                    palette.window: color
                                    implicitHeight: editor.implicitHeight + 2 * Tema.e1
                                    Layout.fillWidth: true
                                    LinhaPreco {
                                        id: editor
                                        enabled: !tela.consulta
                                        x: Tema.estreito ? Tema.e2 : Tema.medida.folgaLinha
                                        y: Tema.e1
                                        width: parent.width - 2 * x
                                        larguraValor: quadroPrecos.valor
                                        lugarDoLucro: tabela === 1 && tela.vista !== "precos" ? lucroPrincipal : null
                                        lugarDoPreco: tabela === 1 && tela.vista !== "precos" ? (tela.servico ? precoServico : precoPrincipal) : null
                                        tabela: faixaPreco.modelData.tabela
                                        nome: faixaPreco.modelData.nome
                                        lucroInicial: faixaPreco.modelData.lucro
                                        precoInicial: faixaPreco.modelData.preco
                                        readonly property var daTabela: tela.linhaGravada(faixaPreco.modelData.tabela)
                                        lucroDaTabela: daTabela.lucro
                                        precoDaTabela: daTabela.preco
                                        custoDaTabela: tela.custoGravado
                                        gravada: !tela.nova
                                        digitado: faixaPreco.modelData.digitado || ""
                                        custo: campoCusto.texto
                                        verLucro: tela.verCustos
                                        destaque: tabela === 1
                                        onEditado: {
                                            tela.conferirAcompanha()
                                            tela.marcarAlterado()
                                        }
                                    }
                                }
                            }
                        }
                        Nota {
                            visible: !tela.verCustos
                            // 016 T084 M2 (dono, 09/12): sem falar de custo nem de lucro, que o cliente lê do balcão.
                            text: "Mudar o preço de venda de uma peça já cadastrada pede a senha do gerente."
                            font: Tema.letra.apoio
                            Layout.fillWidth: true
                        }
                        // 0.9.20 (dono, 20/12/2026): vem ligado na peça nova e desliga sozinho quando alguém digita um
                        // preço ou um lucro.
                        Marcar {
                            id: marcaAcompanha
                            enabled: !tela.consulta
                            objectName: "acompanharTabela"
                            text: "Acompanhar tabela principal"
                            Layout.fillWidth: true
                            Layout.maximumWidth: Tema.fino ? Number.POSITIVE_INFINITY : implicitWidth
                            checked: tela.acompanha
                            onToggled: {
                                tela.mudarAcompanha(checked)
                                // O clique soltou a ligação; a marca mostra sempre o que vale (a prévia pode ser fechada).
                                checked = Qt.binding(() => tela.acompanha)
                            }
                        }
                        Nota {
                            objectName: "explicaAcompanhar"
                            // Só para quem vê o lucro, e com o olho aberto.
                            visible: tela.comLucro
                            text: tela.acompanha ? "Os preços seguem o lucro sugerido das tabelas."
                                  : "As tabelas não mexem nestes preços. Ligue para eles voltarem a seguir as tabelas."
                            font: Tema.letra.apoio
                            Layout.fillWidth: true
                        }
                        Nota {
                            objectName: "desfazerPreco"
                            // Quem não vê custos mudou um preço nesta ficha (também escrevendo o mesmo valor): salvar pede
                            // a senha do gerente. A saída, sem senha, é a marca acima.
                            visible: !tela.verCustos && !tela.nova && tela.acompanhaGravado && !tela.acompanha
                            text: "Não quer mudar o preço? Toque em “Acompanhar tabela principal” e ele continua como estava."
                            font: Tema.letra.apoio
                            Layout.fillWidth: true
                        }
                        Lugar { id: avisoTabelas; visible: notaPrecosMudaram.linhas.length > 0 }
                    }
                    ColumnLayout {
                        Layout.alignment: Qt.AlignTop
                        Layout.fillWidth: true
                        Layout.preferredWidth: tela.duas ? (vistaPrecos.width - tela.vao) * 0.41 : 0
                        Layout.minimumWidth: tela.duas ? Layout.preferredWidth : 0
                        Layout.maximumWidth: tela.duas ? Layout.preferredWidth : Number.POSITIVE_INFINITY
                        spacing: tela.vao
                        Bloco {
                            titulo: "Oferta"
                            enabled: !tela.consulta
                            Marcar {
                                id: emOferta
                                text: "Em oferta"
                                Layout.fillWidth: true
                                Layout.maximumWidth: Tema.fino ? Number.POSITIVE_INFINITY : implicitWidth
                                onToggled: {
                                    tela.marcarAlterado()
                                    if (checked)
                                        ofertaPreco.focarSempre()
                                }
                            }
                            Linha {
                                enabled: emOferta.checked
                                spacing: Tema.e3
                                Layout.fillWidth: true
                                Campo {
                                    id: ofertaPreco
                                    sensivel: false
                                    rotulo: "Preço da oferta"
                                    prefixo: "R$"
                                    numerico: true
                                    maximo: 18
                                    Layout.fillWidth: true
                                    onEditado: tela.marcarAlterado()
                                    onSaiu: tela.formatarCampo(ofertaPreco, "dinheiro")
                                }
                                Campo {
                                    id: ofertaAte
                                    rotulo: "Até o dia"
                                    dica: "dd/mm/aaaa"
                                    maximo: 10
                                    numerico: true
                                    Layout.fillWidth: true
                                    onEditado: tela.marcarAlterado()
                                }
                            }
                            Nota {
                                id: prazoOferta
                                readonly property bool ehAviso: true
                                ProtecaoAviso { parent: rolagem.contentItem; limite: prazoOferta; visible: prazoOferta.visible && !!tela.ficha && tela.ficha.ofertaPreco !== '' && !tela.ficha.ofertaValendo && !tela.alterado }
                                visible: emOferta.checked
                                text: tela.ficha && tela.ficha.ofertaPreco !== "" && !tela.ficha.ofertaValendo && !tela.alterado
                                      ? "Esta oferta já venceu: a venda usa o preço normal."
                                      : "Na venda, entra no lugar do preço “" + (tela.precos.length > 0 ? tela.precos[0].nome : "") + "”. Sem data, vale até desmarcar."
                                color: tela.ficha && tela.ficha.ofertaPreco !== "" && !tela.ficha.ofertaValendo && !tela.alterado ? Tema.vermelho : Tema.tintaSuave
                                font: Tema.letra.apoio
                                Layout.fillWidth: true
                            }
                            Marcar {
                                id: precoAberto
                                text: "Preço digitado na hora da venda"
                                Layout.fillWidth: true
                                Layout.maximumWidth: Tema.fino ? Number.POSITIVE_INFINITY : implicitWidth
                                onToggled: tela.marcarAlterado()
                            }
                        }
                        Bloco {
                            titulo: "Limites"
                            Lugar { id: limitesPrecos }
                            LinkAcao {
                                text: "Autorizar alteração"
                                enabled: tela.alterado && !tela.carregando && tela.alteracaoProtegida()
                                onClicked: tela.salvar()
                                ToolTip.visible: hovered && !enabled
                                ToolTip.text: "Mude o preço, o desconto ou a comissão para pedir a autorização."
                            }
                        }
                    }
                }
                Campo {
                    id: campoCusto
                    parent: tela.vista === "precos" ? custoTabela : custoPrincipal
                    enabled: !tela.consulta
                    // OLHO-1 (decisão do proprietário, 25/11/2026): com o olho fechado, o custo
                    // some com o título, e o preço sobe para o lugar dele.
                    visible: tela.comLucro
                    sensivel: true
                    grupoPrivado: "custos_ficha"
                    rotulo: "Custo"
                    prefixo: "R$"
                    numerico: true
                    maximo: 18
                    Layout.fillWidth: true
                    onEditado: {
                        tela.recalcularPrecos()
                        tela.marcarAlterado()
                    }
                    onSaiu: tela.formatarCampo(campoCusto, "dinheiro")
                }
                Nota {
                    id: notaPrecosMudaram
                    parent: tela.vista === "precos" ? avisoTabelas : tela.servico ? atalhoServico : avisoPrincipal
                    readonly property bool ehAviso: true
                    readonly property var linhas: tela.precosQueMudaram.filter(x => !x.custo || tela.comLucro)
                    ProtecaoAviso { parent: rolagem.contentItem; limite: notaPrecosMudaram }
                    objectName: "precosQueMudaram"
                    visible: linhas.length > 0
                    text: "Mudou no cadastro enquanto esta ficha estava aberta:\n"
                          + linhas.map(x => x.nome + (x.antes === x.depois ? "" : ": " + x.antes + " → " + x.depois)).join("\n")
                    font: Tema.letra.apoio
                    Layout.fillWidth: true
                }

                Bloco {
                    id: cartaoEstoque
                    objectName: "cartaoEstoque"
                    parent: tela.vista === "estoque" ? estoqueDetalhes : estoquePrincipal
                    titulo: "Estoque"
                    icone: "caixa"
                    acao: !tela.nova && !tela.consulta && !tela.ficha?.juntadaCom ? "Ajustar" : ""
                    onClicou: {
                        if (tela.alterado) {
                            tela.salveAntes("Salve as alterações antes de ajustar o estoque.", botao)
                            return
                        }
                        tela.abrirAjuste()
                    }
                    Campos {
                        enabled: !tela.consulta
                        columns: Tema.fino ? 1 : 3
                        ColumnLayout {
                            visible: !tela.nova
                            Layout.fillWidth: true
                            spacing: Tema.e1
                            Rotulo { text: "Em estoque" }
                            Rectangle {
                                radius: Tema.medida.raioCampo
                                color: Tema.campoFixo
                                implicitHeight: Math.max(Tema.medida.campo, saldo.implicitHeight + Tema.e2)
                                Layout.fillWidth: true
                                Text {
                                    id: saldo
                                    anchors.centerIn: parent
                                    width: parent.width - 2 * Tema.e2
                                    text: tela.ficha ? tela.ficha.estoque + " " + tela.ficha.unidade : ""
                                    textFormat: Text.PlainText
                                    color: tela.ficha && tela.ficha.estoqueValor <= 0 ? Tema.erro : Tema.tinta
                                    font: Tema.letra.corpo
                                    wrapMode: Text.Wrap
                                }
                            }
                        }
                        Campo {
                            id: estoqueInicial
                            visible: tela.nova
                            rotulo: "Estoque inicial"
                            tituloInteiro: true
                            sufixo: unidade.texto
                            numerico: true
                            maximo: 14
                            Layout.fillWidth: true
                            onEditado: tela.marcarAlterado()
                            onSaiu: tela.formatarCampo(estoqueInicial, "quantidade")
                        }
                        Campo {
                            id: estoqueMinimo
                            rotulo: "Mínimo"
                            entrada.Accessible.name: "Estoque mínimo"
                            sufixo: unidade.texto
                            numerico: true
                            maximo: 14
                            Layout.fillWidth: true
                            onEditado: tela.marcarAlterado()
                            onSaiu: tela.formatarCampo(estoqueMinimo, "quantidade")
                        }
                        Campo {
                            id: local
                            corretor: "produto_salvar"
                            participa: tela.visible
                            valorEnviado: d => d.local
                            rotulo: "Local"
                            entrada.Accessible.name: "Local na prateleira"
                            dica: "Ex.: A-03"
                            maximo: 40
                            sugestoes: tela.sugestoes.locais
                            Layout.fillWidth: true
                            onEditado: tela.marcarAlterado()
                        }
                    }
                    Lugar { id: peEstoque; visible: !tela.nova && tela.vista === "principal" }
                    Nota {
                        visible: tela.vista === "estoque" && !tela.nova
                        text: "na prateleira, pelo sistema"
                        font: Tema.letra.apoio
                        Layout.fillWidth: true
                    }
                }
                LinkAcao {
                    id: verHistorico
                    parent: tela.servico ? historicoServico : peEstoque
                    text: "Histórico"
                    onClicked: tela.mudarVista("estoque", listaHistorico)
                }
                Lugar {
                    id: estoqueDetalhes
                    visible: tela.vista === "estoque" && !tela.servico
                }
                Bloco {
                    id: historicoDaPeca
                    objectName: "cartaoHistorico"
                    visible: tela.vista === "estoque"
                    titulo: "Histórico"
                    Nota {
                        visible: text !== ""
                        text: tela.nova ? "O histórico começa quando a peça for salva." : tela.registro
                        font: Tema.letra.corpo
                        Layout.fillWidth: true
                    }
                    ColumnLayout {
                        visible: listaHistorico.count > 0
                        spacing: 0
                        Layout.fillWidth: true
                        CabecalhoLista {
                            Layout.fillWidth: true
                            colunasDaLista: [{titulo:"Quando", largura:listaHistorico.larguraData}, {titulo:"Usuário", largura:listaHistorico.pessoa},
                                             {titulo:"Alteração"}].concat(tela.movimentos.length ? [{titulo:"Estoque", largura:listaHistorico.pessoa, direita:true}] : [])
                        }
                        ListaBase {
                            id: listaHistorico
                            objectName: "listaHistoricoPeca"
                            Layout.fillWidth: true
                            Layout.preferredHeight: Math.min(contentHeight, Math.max(Tema.medida.linhaDupla * 2, rolagem.height / 2))
                            readonly property real larguraData: Tema.medida.linhaDupla * 2 + Tema.e6
                            readonly property real pessoa: width / 6
                            model: (tela.ficha?.historico || []).concat(tela.movimentos).sort((a,b) => Date.parse(b.quando) - Date.parse(a.quando))
                            delegate: LinhaBase {
                                id: registroDaPeca
                                required property var modelData
                                required property int index
                                property bool expandido: false
                                readonly property var detalhes: (modelData.detalhes || []).filter(d => tela.comLucro || !/^(Custo|Lucro)/.test(d))
                                readonly property string descricao: modelData.descricao + (modelData.quantidade ?
                                    " · " + (modelData.quantidade.startsWith("-") ? "" : "+") + modelData.quantidade + " " + tela.ficha.unidade : "")
                                ordemDaLinha: index
                                nomeDaLinha: [quando.text, usuario.text, descricao, saldoDepois.text].join(" ")
                                onAbriuLinha: expandido = !expandido
                                ColumnLayout {
                                    Layout.fillWidth: true
                                    GridLayout {
                                        Layout.fillWidth: true
                                        columns: Tema.estreito ? 1 : 4
                                        columnSpacing: Tema.medida.vaoLinha
                                        Nota {
                                            id: quando
                                            text: tela.dataHora(registroDaPeca.modelData.quando)
                                            font: Tema.letra.corpo
                                            Layout.preferredWidth: listaHistorico.larguraData
                                        }
                                        Nota {
                                            id: usuario
                                            text: registroDaPeca.modelData.usuario || "—"
                                            wrapMode: Text.Wrap
                                            font: Tema.letra.corpo
                                            Layout.preferredWidth: Tema.estreito ? -1 : listaHistorico.pessoa
                                            Layout.fillWidth: Tema.estreito
                                        }
                                        Nota {
                                            text: registroDaPeca.descricao
                                            wrapMode: Text.Wrap
                                            color: Tema.tinta
                                            font: Tema.letra.corpo
                                            Layout.fillWidth: true
                                        }
                                        Nota {
                                            id: saldoDepois
                                            visible: tela.movimentos.length && (!Tema.estreito || text !== "")
                                            text: registroDaPeca.modelData.saldo !== undefined ?
                                                (Tema.estreito ? "Estoque: " : "") + registroDaPeca.modelData.saldo + " " + tela.ficha.unidade : ""
                                            font: Tema.letra.corpo
                                            wrapMode: Text.Wrap
                                            horizontalAlignment: Tema.estreito ? Text.AlignLeft : Text.AlignRight
                                            Layout.preferredWidth: Tema.estreito ? -1 : listaHistorico.pessoa
                                            Layout.fillWidth: Tema.estreito
                                        }
                                    }
                                    Nota {
                                        visible: registroDaPeca.expandido && text !== ""
                                        text: registroDaPeca.detalhes.join("\n")
                                        font: Tema.letra.apoio
                                        wrapMode: Text.Wrap
                                        Layout.fillWidth: true
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    EscolherUnidade {
        id: escolherUnidade
        rascunho: tela
        onClosed: if (tela.ficha) tela.aoFecharJanelinha()
        onEscolhida: (sigla) => {
            if (unidade.texto !== sigla) {
                unidade.texto = sigla
                tela.marcarAlterado()
            }
            if (!tela.alterado && !escolherUnidade.campos && tela.rascunhoId && !tela.trabalhoDesativadoId)
                tela.concluirRascunho()
            unidade.erro = ""
            const s = Api.chamar("produto_sugestoes")
            if (s.ok)
                tela.sugestoes = s.dados
        }
    }

    Painel {
        id: painelVariacao
        objectName: "painelVariacao"
        property bool emCurso: false
        property bool conferindo: false
        property bool gravando: false
        property string origem: ""
        property string aviso: ""
        onOpened: {
            if (conferindo) Qt.callLater(tela.iluminarVariacao)
            else (tela.temGrade ? varNova : varAtual).focarSempre()
        }
        voltarUmPasso: () => {
            if (gravando) return true
            if (!tela.estadoVariacao()) return false
            ServicosDaTela.confirmarDescarteOuAnotarNaJanelinha("Descartar alterações?",
                "Anote o tamanho ou a cor e a comissão para continuar depois.",painelVariacao,
                () => {
                    tela.descartarRascunho(() => painelVariacao.close())
                    return false
                }, () => {
                    if (!tela.guardarRascunhoAgora(true)) return false
                    // A ficha continua aberta. A próxima edição não pode substituir a variação anotada.
                    tela.rascunhoId = ""
                    tela.rascunhoStatus = ""
                    tela.chave = Api.novaChave()
                    return true
                },false)
            return true
        }
        onAboutToHide: {
            luzVariacao.semDestaque(true)
            ServicosDaTela.orientarVariacao(false)
            emCurso = false
            timerRascunho.stop()
            if (tela.ficha) tela.alterado = comparacao.mudou(tela.dadosDaFicha())
        }
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Tamanho ou cor"
        contentItem: Item {
            implicitHeight: formularioVariacao.implicitHeight
            ColumnLayout {
                id: formularioVariacao
                anchors.fill: parent
                spacing: Tema.e4
                MioloDaJanelinha {
                    id: mioloDaVariacao
                    campoAVista: true
                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso { visible: painelVariacao.conferindo && painelVariacao.aviso !== "" }
                        text: painelVariacao.conferindo ? (painelVariacao.aviso || "Confirme a comissão de " + varNova.texto + ".")
                              : "O novo tamanho ou cor terá código próprio e estoque zero. Os preços, os dados fiscais e os carros serão copiados."
                        font: Tema.letra.corpo
                        Layout.fillWidth: true
                    }
                    Flow {
                        visible: tela.temGrade
                        spacing: Tema.e2
                        Layout.fillWidth: true
                        Repeater {
                            model: tela.temGrade ? tela.ficha.gradeItens : []
                            delegate: Botao {
                                required property var modelData
                                text: (modelData.variacao || "—") + " · " + modelData.estoque + " " + tela.ficha.unidade
                                tipo: modelData.id === tela.ficha.id ? "principal" : "secundario"
                                pequeno: true
                                width: Math.min(implicitWidth, parent.width)
                                enabled: !tela.alterado && !painelVariacao.gravando
                                onClicked: tela.abrirOutro(modelData.id)
                            }
                        }
                    }
                    Campo {
                        id: varAtual
                        onEditado: tela.marcarAlterado()
                        corretor: "produto_variacao_criar"
                        valorEnviado: d => d.atual
                        visible: !tela.temGrade
                        rotulo: "Este produto é"
                        dica: "Ex.: P, 38, Azul M"
                        maximo: 30
                        Layout.fillWidth: true
                        onConfirmado: varNova.focarSempre()
                    }
                    Campo {
                        id: varNova
                        onEditado: tela.marcarAlterado()
                        corretor: "produto_variacao_criar"
                        valorEnviado: d => d.nova
                        rotulo: "Novo tamanho ou cor"
                        dica: "Ex.: M, 40, Azul G"
                        maximo: 30
                        Layout.fillWidth: true
                        onConfirmado: painelVariacao.conferindo ? tela.iluminarVariacao() : tela.criarVariacao()
                    }
                    Campo {
                        id: varTaxa
                        grupoPrivado: "comissao"
                        objectName: "comissaoVariacao"
                        visible: painelVariacao.conferindo
                        rotulo: "Comissão do vendedor"
                        dica: "Usar a taxa do vendedor"
                        sufixo: "%"
                        numerico: true
                        maximo: 8
                        Layout.fillWidth: true
                        onEditado: tela.marcarAlterado()
                        onSaiu: tela.formatarCampo(varTaxa,"percentual")
                        onConfirmado: salvarVariacao.forceActiveFocus()
                    }
                }
                RowLayout {
                    Layout.alignment: Qt.AlignRight
                    spacing: Tema.e3
                    Botao {
                        id: salvarVariacao
                        text: painelVariacao.conferindo ? "Salvar" : "Conferir comissão"
                        enabled: !painelVariacao.gravando
                        onClicked: tela.criarVariacao()
                    }
                }
            }
            Guia { id: luzVariacao }
        }
    }

    AjusteEstoque {
        id: ajusteEstoque
        nomePeca: tela.ficha?.nome || ""
        rascunho: tela
        onClosed: if (tela.ficha) tela.aoFecharJanelinha()
        onAjustado: (fichaNova) => {
            tela.concluirRascunho()
            tela.preencher(fichaNova)
            if (tela.vista === "estoque") tela.lerMovimentos()
            ServicosDaTela.avisar("Estoque ajustado para " + fichaNova.estoque + " " + fichaNova.unidade + ".", "ok")
        }
    }

    Component.onCompleted: carregar()
    StackView.onActivated: {
        conferirAcessoAosCustos()
        if (ServicosDaTela.retornandoDeF11)
            return
        if (guiarAoAbrir) {
            // T081 F3: rascunho retomado: a guia acende no que falta; sem pendência, cursor no fim do nome.
            guiarAoAbrir = false
            Qt.callLater(() => {
                if (!ServicosDaTela.temJanelinhaAberta && !ServicosDaTela.iniciarValidacaoProgressiva(tela, tela.pendenciasDeValidacao) && tela.vista === "principal")
                    nome.focarNoFim()
            })
            return
        }
        if (nova && vista === "principal")
            nome.focar()
        else
            rolagem.forceActiveFocus()
    }
}
