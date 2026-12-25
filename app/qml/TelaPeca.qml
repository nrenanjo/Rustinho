import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Cadastro de uma peça: uma tela só, em faixas, sem abas.
FocusScope {
    id: tela
    readonly property var janela: ApplicationWindow.window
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
    // 016 T085 (dono, 09/12): depois de salvar aqui, sem nada mudado, o botão "Salvar" vira "Nova peça": a peça já
    // está guardada, então abrir uma ficha em branco não perde nada. O F2 continua só salvando (dono, 10/12).
    property bool salvouAqui: false
    // Revisão Sonnet (achado 2): o salvar é síncrono; um duplo-clique ou Enter repetido cairia no "Nova peça"
    // que acabou de aparecer e abriria uma ficha em branco sem a pessoa pedir. Logo depois de salvar, ele espera 1 s.
    // Um Timer, não o relógio do sistema: um acerto de hora para trás não deixa o botão parado (2ª revisão, achado 3).
    Timer { id: guardaNovaPeca; interval: 1000 }
    readonly property bool mostraNovaPeca: salvouAqui && !alterado && !apagada && !nova
    property bool carregando: true
    property bool mostrarOutros: false
    // R1 (REC-1 / REC-2): retrato único do estado da ficha e indicador honesto de rascunho guardado.
    property var rascunhoRecuperado: null
    // T081 F5: a ficha (no formato do `coletar()`) como estava quando o rascunho começou; vai junto no retrato.
    property var fichaBase: null
    // T081 F3: rascunho retomado → a guia acende no que falta; vindo dos Rascunhos → salvar volta para lá.
    property bool guiarAoAbrir: false
    property bool voltarAoConcluir: false
    property string trabalhoDesativadoId: ""
    property alias rascunhoId: comparacao.rascunhoId
    property alias rascunhoStatus: comparacao.rascunhoStatus
    property alias rascunhoFalhou: comparacao.rascunhoFalhou
    // 016 T080: na janela baixa e estreita (ex.: 480x340), o topo (seta, nome e botões, com o olho) rola junto
    // com a ficha, como no Financeiro: fixo, ele ocupava mais da metade da altura e a ficha não tinha onde rolar
    // (dev1d P6 A3/A13 e A8). O Esc continua voltando. Só na fina: deitada e larga (ex.: 900x520) o topo cabe numa
    // linha e continua fixo, com o recorte do destaque abaixo dele (A10).
    readonly property bool topoRola: Tema.baixo && Tema.fino
    // D-09: custo e % de lucro só para quem vê os resultados (vem da ficha).
    readonly property bool verCustos: !!ficha && !!ficha.verCustos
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

    // ---------- Carregar e salvar ----------

    function carregar() {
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
            janela.avisar(r.erro, "erro")
            janela.voltar()
            return
        }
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
            if (anotada)
                juntarPrecos(anotada, base)
            const m = produtoId && anotada && base ? janela.mesclarRascunho(base, anotada, fichaBase) : null
            if (m && m.conflitos.length > 0) {
                carregando = false
                janela.escolherDoRascunho(m.conflitos.map(c => ({
                    chave: c.chave, rotulo: rotuloDoCampo(c.chave),
                    agora: textoDoCampo(c.chave, c.agora), anotado: textoDoCampo(c.chave, c.anotado)
                })), escolhas => {
                    for (const c of m.conflitos)
                        m.ficha[c.chave] = escolhas[c.chave] === "agora" ? c.agora : c.anotado
                    if (escolhas.precos === "agora")
                        m.ficha.acompanha = acompanhaGravado
                    restaurarRetrato(Object.assign({}, est, { ficha: m.ficha }))
                    rascunhoStatus = alterado ? status : ""
                    Qt.callLater(() => {
                        if (!janela.iniciarValidacaoProgressiva(tela, tela.pendenciasDeValidacao))
                            nome.focarNoFim()
                    })
                }, () => janela.voltar())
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
    function linhasDePreco() {
        const linhas = []
        for (let i = 0; i < repPrecos.count; i++)
            linhas.push(repPrecos.itemAt(i))
        return linhas
    }
    function conferirAcompanha() {
        acompanha = acompanhaGravado && !desligou && !linhasDePreco().some(l => l.digitado !== "")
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
            codigosFornecedor: "Códigos nos fornecedores", gtins: "Códigos de barras extras"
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
            return v.map(c => c.codigo).filter(x => x).join(", ") || "(vazio)"
        if (Array.isArray(v))
            return v.length ? v.join(", ") : "(vazio)"
        if (typeof v === "object")
            return "Versão " + (k === "fiscal" ? "dos dados fiscais" : "da lista")
        return String(v)
    }

    function coletarRetrato() {
        return {
            ficha: coletar(),
            base: fichaBase,
            emOferta: emOferta.checked,
            blocoFiscal: blocoFiscal,
            mostrarOutros: mostrarOutros,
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
        // A linha de preço em que ninguém mexeu segue o custo que a pessoa escreveu.
        recalcularPrecos()
        // Uma oferta recém-marcada ainda pode não ter preço.
        if (est.emOferta === true && f.ofertaPreco === "" && (!est.base || !est.base.ofertaPreco))
            emOferta.checked = true
        if (Array.isArray(f.codigosFornecedor)) {
            for (let i = 0; i < repFornecedores.count; i++) {
                const linha = repFornecedores.itemAt(i)
                const c = f.codigosFornecedor.find(x => x.fornecedorId === linha.modelData.fornecedorId)
                if (c && typeof c.codigo === "string")
                    linha.campoCodigo.texto = c.codigo
            }
        }
        if (typeof est.blocoFiscal === "string" && est.blocoFiscal !== "")
            blocoFiscal = est.blocoFiscal
        if (typeof est.mostrarOutros === "boolean")
            mostrarOutros = est.mostrarOutros
        if (typeof est.rolagemY === "number")
            Qt.callLater(() => { rolagem.contentY = Math.max(0, Math.min(est.rolagemY, Math.max(0, rolagem.contentHeight - rolagem.height))) })
        alterado = comparacao.mudou(dadosDaFicha())
    }

    // T081 F2: `anotar` vem do "Anotar" da janelinha de descartar; devolve true quando o núcleo guardou.
    function guardarRascunhoAgora(anotar) {
        timerRascunho.stop()
        conferirAlteracao()
        if (!alterado || carregando || trabalhoDesativadoId !== "")
            return false
        const tituloPeca = nome.texto.trim() !== "" ? nome.texto.trim()
                         : (ficha && ficha.nome ? ficha.nome : (servico ? "Novo serviço" : "Nova peça"))
        const r = Api.chamar("trabalho_guardar", {
            id: rascunhoId,
            tipo: "peca",
            alvoId: ficha && ficha.id ? ficha.id : "",
            titulo: tituloPeca,
            estado: coletarRetrato(),
            baseAtualizadoEm: ficha && ficha.atualizadoEm ? ficha.atualizadoEm : "",
            chaveOperacao: chave,
            anotar: anotar === true
        })
        if (r.ok && r.dados) {
            rascunhoId = r.dados.id || rascunhoId
            rascunhoStatus = "Guardado às " + (r.dados.guardadoHora || "")
            rascunhoFalhou = false
            return true
        }
        rascunhoStatus = "Não foi possível guardar"
        rascunhoFalhou = true
        return false
    }

    function concluirRascunho() {
        timerRascunho.stop()
        if (trabalhoDesativadoId !== "") {
            janela.chamarGerente("trabalho_gerente_concluir", {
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
            janela.descartarTrabalhoDesativado(trabalhoDesativadoId, desc, () => {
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
            Api.chamar("trabalho_descartar", { id: rascunhoId, motivo: "Descartado na ficha de peça" })
        }
        rascunhoId = ""
        rascunhoStatus = ""
        rascunhoFalhou = false
        if (depois)
            depois()
    }

    Timer {
        id: timerRascunho
        interval: 600
        onTriggered: tela.guardarRascunhoAgora()
    }

    function preencher(f, retomando) {
        const emCarga = carregando
        carregando = true
        ficha = f
        nome.texto = f.nome
        codigo.texto = f.codigo
        codigoBarras.texto = f.codigoBarras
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
            acompanhaGravado = f.acompanha !== false
            precosQueMudaram = []
        }
        acompanha = f.acompanha !== false
        desligou = acompanhaGravado && !acompanha && !f.precos.some(p => p.digitado)
        estadoPrecos = f.estadoPrecos || ""
        precos = f.precos
        mostrarOutros = f.precos.some(p => p.tabela > 1 && p.preco !== "")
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
        descontoMaximo.texto = f.descontoMaximo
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
        return Object.assign(f, {emOferta: emOferta.checked})
    }

    function conferirAlteracao() {
        if (!carregando)
            comparacao.conferir(dadosDaFicha(), "peca", ficha ? ficha.id : "", trabalhoDesativadoId)
    }

    function coletar() {
        const listaPrecos = []
        for (let i = 0; i < repPrecos.count; i++) {
            const linha = repPrecos.itemAt(i)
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
        // Código nos fornecedores (16/11/2026): cada linha com o fornecedor, o código que abriu e o de agora.
        const listaCodigosFornecedor = []
        for (let i = 0; i < repFornecedores.count; i++) {
            const linha = repFornecedores.itemAt(i)
            listaCodigosFornecedor.push({ fornecedorId: linha.modelData.fornecedorId, antes: linha.modelData.codigo,
                                          codigo: linha.campoCodigo.texto })
        }
        return {
            id: ficha ? ficha.id : "",
            codigo: codigo.texto,
            nome: nome.texto,
            marca: marca.texto,
            unidade: unidade.texto,
            codigoBarras: codigoBarras.texto,
            gtins: deServico || !ficha || !Array.isArray(ficha.gtins) ? [] : ficha.gtins,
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
            descontoMaximo: descontoMaximo.texto,
            comissao: comissao.texto,
            observacoes: observacoes.texto,
            aplicacoes: listaAplicacoes,
            equivalentes: listaEquivalentes,
            codigosFornecedor: listaCodigosFornecedor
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

    // Mais um tamanho ou cor (copia este produto).
    function criarVariacao() {
        varAtual.erro = ""
        varNova.erro = ""
        const r = Api.gravar("produto_variacao_criar", { id: ficha.id, atual: varAtual.texto, nova: varNova.texto }, chaveVariacao)
        if (!r.ok) {
            (r.campo === "atual" ? varAtual : varNova).erro = r.erro
            return
        }
        painelVariacao.close()
        janela.avisar("“" + r.dados.variacao + "” criado com código " + r.dados.codigo + ". Estoque começa em zero.", "ok")
        produtoId = ficha.id
        carregar()
    }
    function abrirOutro(id) {
        if (id === ficha.id)
            return
        if (alterado) {
            janela.avisar("Salve as alterações antes de trocar de tamanho ou cor.", "info")
            return
        }
        produtoId = id
        carregar()
    }

    function _numeroPositivo(texto) {
        const s = String(texto || "").trim().replace(/\./g, "").replace(",", ".")
        const v = Number(s)
        return s !== "" && !isNaN(v) && v > 0
    }

    function _precoTabela1Linha() {
        for (let i = 0; i < repPrecos.count; i++) {
            const linha = repPrecos.itemAt(i)
            if (linha && linha.tabela === 1)
                return linha
        }
        return null
    }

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
        const linha1 = _precoTabela1Linha()
        if (linha1) {
            const temPreco = _numeroPositivo(linha1.campoPreco.texto)
            const temLucroComCusto = _numeroPositivo(campoCusto.texto) && _numeroPositivo(linha1.campoLucro.texto)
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
        return lista
    }

    function salvar() {
        limparErros()
        if (janela.iniciarValidacaoProgressiva(tela, tela.pendenciasDeValidacao))
            return
        const eraNova = nova
        if (eraNova && sugestaoMudou()) {
            marcarAlterado()
            ServicosDaTela.avisar("Os preços mudaram enquanto a ficha estava aberta. Confira e salve de novo.", "info")
            return
        }
        // D-09: mudar o preço de venda de uma peça cadastrada pede a senha
        // do gerente, para este salvar com estes dados (desconto na venda é
        // outra coisa).
        const pedido = coletar()
        pedido.precos.forEach((p, i) => p.digitado = repPrecos.itemAt(i).digitadoAoSalvar())
        const antes = fichaBase
        const mexeuNosPrecos = pedido.acompanha !== acompanhaGravado || pedido.precos.some(p => p.digitado !== "")
                               || !comparacao.iguais(pedido.custo, custoGravado, "custo")
        pedido.trabalhoId = trabalhoDesativadoId || rascunhoId
        janela.chamarGerente("produto_salvar", pedido, r => {
            if (r.ok) {
                janela.encerrarValidacaoProgressiva(tela)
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
                tela.salvouAqui = true
                guardaNovaPeca.restart()
                janela.avisar(eraNova ? (servico ? "Serviço cadastrado." : "Peça cadastrada.")
                              : tela.precosQueMudaram.length > 0
                              ? "Alterações salvas. Os preços já tinham mudado no cadastro: confira." : "Alterações salvas.", "ok")
                if (tela.voltarAoConcluir) {
                    // T081 F3: veio dos Rascunhos; concluída a ficha, volta para lá.
                    tela.voltarAoConcluir = false
                    janela.voltar()
                }
            } else if (r.campo === "estadoPrecos" && !eraNova) {
                // Nada foi gravado: a ficha passa a mostrar os preços de agora, com tudo o que foi digitado.
                if (tela.trazerDeAgora())
                    ServicosDaTela.avisar(r.erro, "erro")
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
            repPrecos.itemAt(i).campoLucro.erro = ""
            repPrecos.itemAt(i).campoPreco.erro = ""
        }
        for (let i = 0; i < repFornecedores.count; i++)
            repFornecedores.itemAt(i).campoCodigo.erro = ""
    }

    function mostrarErro(campo, mensagem) {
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
            const cf = campo.match(/^codigosFornecedor\.(\d+)$/)
            if (p) {
                const numero = parseInt(p[2])
                if (numero > 1)
                    mostrarOutros = true
                for (let i = 0; i < repPrecos.count; i++) {
                    const linha = repPrecos.itemAt(i)
                    if (linha.tabela === numero)
                        alvo = p[1] === "preco" ? linha.campoPreco : linha.campoLucro
                }
            } else if (a) {
                const linha = repAplicacoes.itemAt(parseInt(a[1]))
                if (linha)
                    alvo = linha.campo(a[2])
            } else if (e) {
                const linha = repEquivalentes.itemAt(parseInt(e[1]))
                if (linha)
                    alvo = linha.campo(e[2])
            } else if (cf) {
                const linha = repFornecedores.itemAt(parseInt(cf[1]))
                if (linha)
                    alvo = linha.campoCodigo
            }
        }
        if (alvo) {
            alvo.erro = mensagem
            rolarAte(alvo, () => {
                if (typeof alvo.focar === "function")
                    alvo.focar()
            })
        }
        janela.avisar(mensagem, "erro")
    }

    function rolarAte(item, aoTerminar) {
        if (!item)
            return
        if (janela && typeof janela.rolarAteItem === "function") {
            janela.rolarAteItem(rolagem, item, 120, aoTerminar)
            return
        }
        const y = item.mapToItem(rolagem.contentItem, 0, 0).y
        if (y < rolagem.contentY + 20 || y + item.height > rolagem.contentY + rolagem.height - 20)
            rolagem.contentY = Math.max(0, Math.min(y - 120, rolagem.contentHeight - rolagem.height))
        if (typeof aoTerminar === "function")
            aoTerminar(false)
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
            if (alterado)
                timerRascunho.restart()
            else
                timerRascunho.stop()
            if (janela)
                janela.reavaliarValidacaoProgressiva(tela)
        }
    }

    // 016 T075: a peça apagada abre só para consulta (o link da história); nada nela muda mais.
    readonly property bool apagada: !!ficha && !!ficha.apagada

    function apagar() {
        if (!ficha || !ficha.id)
            return
        const id = ficha.id
        const nomePeca = ficha.nome || "esta peça"
        janela.confirmar("Apagar " + nomePeca + "?",
                         "Ela some das listas, das buscas e do leitor. As vendas, compras e ordens de serviço que já "
                         + "têm ela continuam com o nome dela. Isto não se desfaz.",
                         "Apagar", () => {
            janela.chamarGerente("produto_apagar", { id: id }, r => {
                if (!r.ok) {
                    janela.avisar(r.erro, "erro")
                    return
                }
                tela.concluirRascunho()
                janela.avisar("Peça " + r.dados.nome + " apagada.", "ok")
                janela.voltar()
            })
        }, "perigo")
    }

    function aoEsc() {
        conferirAlteracao()
        if (trabalhoDesativadoId !== "") {
            const desc = nome.texto.trim() || (ficha && ficha.nome ? ficha.nome : "Peça")
            janela.confirmarSaidaTrabalhoDesativado(desc, () => janela.voltar())
        } else if (alterado)
            janela.confirmarDescarteOuAnotar("Descartar alterações?",
                                             "O que você mudou nesta peça ainda não foi salvo. Anotar guarda nos Rascunhos para terminar depois.",
                                             () => tela.descartarRascunho(() => janela.voltar()),
                                             () => tela.guardarRascunhoAgora(true))
        else
            janela.voltar()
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
        aplicacoes.append({ montadora: "", modelo: "", motor: "", anoInicio: "", anoFim: "", observacao: "" })
        marcarAlterado()
        Qt.callLater(() => {
            const linha = repAplicacoes.itemAt(aplicacoes.count - 1)
            if (linha) {
                linha.focar()
                rolarAte(linha)
            }
        })
    }

    function adicionarEquivalente() {
        equivalentes.append({ marca: "", codigo: "" })
        marcarAlterado()
        Qt.callLater(() => {
            const linha = repEquivalentes.itemAt(equivalentes.count - 1)
            if (linha) {
                linha.focar()
                rolarAte(linha)
            }
        })
    }

    ConferirPrecos { id: conferirPrecos }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active && !tela.apagada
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
        janela.substituir("TelaPeca", { produtoId: "" })
    }

    // ---------- Tela ----------

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.margem
        anchors.topMargin: Tema.margem - 12
        anchors.bottomMargin: 0
        spacing: 12

        // O lugar do topo fixo; com `topoRola`, o mesmo topo passa para `lugarDoTopoNaRolagem`.
        Item {
            id: lugarDoTopoFixo
            visible: !tela.topoRola
            Layout.fillWidth: true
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
                let s = "Código " + (tela.ficha.codigo || "a definir")
                if (tela.ficha.atualizadoEm) {
                    const nova = tela.ficha.atualizadoEm === tela.ficha.criadoEm
                    s += (nova ? " · cadastrada" : " · alterada")
                         + (tela.ficha.atualizadoPor ? " por " + tela.ficha.atualizadoPor : "")
                         + " em " + tela.dataHora(tela.ficha.atualizadoEm)
                }
                return s
            }
            Layout.fillWidth: true
            Rotulo {
                readonly property bool estadoDoTopo: true
                readonly property bool ehAviso: true
                ProtecaoAviso { visible: tela.rascunhoFalhou }
                visible: tela.alterado && tela.rascunhoStatus !== ""
                text: tela.rascunhoStatus
                color: tela.rascunhoFalhou ? Tema.vermelhoNo(palette.window) : Tema.tintaSuaveNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: 6
            }
            Rotulo {
                readonly property bool estadoDoTopo: true
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                visible: tela.alterado
                text: "Não salvo"
                color: Tema.vermelhoNo(palette.window)
                Layout.alignment: Qt.AlignVCenter
                Layout.rightMargin: 6
            }
            Botao {
                visible: !tela.nova && !tela.alterado && !tela.apagada
                text: "Etiqueta"
                icone: "impressora"
                tipo: "secundario"
                onClicked: tela.janela.abrir("TelaEtiquetas", { produtoId: tela.ficha.id })
            }
            // 016 T075 (pedido do dono, 09/12): a lixeira ao lado da Etiqueta, só na peça já salva e sem mudança.
            // 016 T084 (dono, 09/12): "só a lixeira é suficiente, assim o botão pode ser menor": sem texto, quadrado.
            Botao {
                objectName: "botaoApagarPeca"
                visible: !tela.nova && !tela.alterado && !tela.apagada
                icone: "lixeira"
                largura: altura
                leftPadding: 0
                rightPadding: 0
                Accessible.name: "Apagar a peça"
                tipo: "perigo"
                onClicked: tela.apagar()
            }
            Botao {
                visible: !tela.apagada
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
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            contentWidth: width
            contentHeight: corpo.y + corpo.implicitHeight + Tema.margem + 2
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}

            // 016 T080: o lugar do topo quando ele rola junto (`tela.topoRola`).
            Item {
                id: lugarDoTopoNaRolagem
                visible: tela.topoRola
                width: rolagem.width - 14
                height: tela.topoRola ? cabecalhoDaPeca.implicitHeight : 0
            }

            Linha {
                id: corpo
                // Duas colunas só quando os campos das duas cabem inteiros (os códigos e a pílula na esquerda, o lucro e o
                // preço na direita); senão, uma embaixo da outra.
                readonly property real larguraDaDireita: Math.min(420, Math.max(340, width * 0.33))
                readonly property bool duasColunas: width - columnSpacing - larguraDaDireita >= 500
                // T075: na peça apagada os campos ficam só para ler (a rolagem continua).
                enabled: !tela.apagada
                width: rolagem.width - 14
                y: tela.topoRola ? lugarDoTopoNaRolagem.height + 12 : 6
                columns: duasColunas ? 2 : 1
                spacing: 18

                // ---------- Coluna da esquerda ----------
                ColumnLayout {
                    // As larguras das duas colunas são ditas aqui (Linha.ajustar não mexe nelas).
                    readonly property bool manterLargura: true
                    spacing: 14
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignTop

                    Faixa {
                        titulo: tela.servico ? "Serviço" : "Peça"
                        Layout.fillWidth: true

                        Nota {
                            id: pecaApagada
                            readonly property bool ehAviso: true
                            ProtecaoAviso { parent: rolagem.contentItem; limite: pecaApagada }
                            objectName: "notaApagada"
                            visible: tela.apagada
                            text: "Esta peça foi apagada. Ela não aparece mais nas listas nem nas buscas, e nada nela "
                                  + "muda mais. As vendas, compras e ordens de serviço que já têm ela continuam com o nome dela."
                            font.pixelSize: 14
                            wrapMode: Text.WordWrap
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
                                    : "Juntada com " + (tela.ficha.juntadas || []).join(", ") + ". O histórico abaixo inclui o delas."
                            font.pixelSize: 14
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }

                        Pilulas {
                            nome: "Tipo do cadastro"
                            pequenas: true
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
                            corretor: "produto_salvar"
                            valorEnviado: d => d.nome
                            rotulo: tela.servico ? "Nome do serviço" : "Nome da peça"
                            dica: tela.servico ? "Ex.: Troca de óleo, instalação" : "Ex.: Rolamento roda traseira"
                            maximo: 120
                            tamanhoFonte: 18
                            altura: 44
                            Layout.fillWidth: true
                            onEditado: tela.marcarAlterado()
                        }
                        Linha {
                            id: codigos
                            // Sem lugar para os três códigos e a pílula com os títulos inteiros, o original vai para a
                            // linha de baixo.
                            readonly property bool apertado: !dobrar && width < 680
                            columns: dobrar ? colunasEstreito : apertado ? 3 : 999
                            spacing: 12
                            Layout.fillWidth: true
                            Campo {
                                id: codigo
                                rotulo: "Código interno"
                                // Vazio: o Rustinho dá o código ao salvar, da faixa deste caixa.
                                dica: !tela.ficha ? "" : tela.nova
                                      ? (tela.ficha.codigoPrevisto ? "Automático: " + tela.ficha.codigoPrevisto : "Automático")
                                      : "A definir"
                                maximo: 60
                                Layout.preferredWidth: 130
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: codigoBarras
                                objectName: "campoCodigoBarras"
                                visible: !tela.servico
                                // Verde quando o código de barras confere (dígito final certo, 0.9.18).
                                conferir: "gtin"
                                rotulo: "Código de barras"
                                dica: "Passe o leitor aqui"
                                // T087: aceita o código que não é GTIN (até 60, como o núcleo).
                                maximo: 60
                                Layout.preferredWidth: 190
                                onEditado: tela.marcarAlterado()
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
                             && !codigoBarras.gtinValido(limpo) && !codigoBarras.gtinValido(limpo.replace(/-/g, ""))
                                texto: "Cód.não-GTIN"
                                verde: true
                                Layout.alignment: Qt.AlignBottom | Qt.AlignLeft
                                Layout.bottomMargin: Math.max(0, (codigoBarras.altura - implicitHeight) / 2)
                            }
                            Campo {
                                id: codigoOriginal
                                visible: !tela.servico
                                rotulo: "Código original / fabricante"
                                maximo: 60
                                Layout.fillWidth: true
                                Layout.columnSpan: codigos.apertado ? 3 : 1
                                onEditado: tela.marcarAlterado()
                            }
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
                            font.family: Tema.texto
                            font.pixelSize: 13
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                        Nota {
                            visible: !tela.servico && !!tela.ficha && Array.isArray(tela.ficha.gtins) && tela.ficha.gtins.length > 0
                                     && (tela.ficha.gtins.length > 1 || tela.ficha.gtins[0].origem !== "manual")
                            text: !tela.ficha || !Array.isArray(tela.ficha.gtins) ? ""
                                  : "GTINs registrados: " + tela.ficha.gtins.map(g => g.gtin + " (" + (g.tipo === "tributavel" ? "tributável" : "comercial") + " · " + g.origem + ")").join("  ·  ")
                            font.pixelSize: 13
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                        Linha {
                            spacing: 12
                            Layout.fillWidth: true
                            Campo {
                                id: marca
                                corretor: "produto_salvar"
                                valorEnviado: d => d.marca
                                visible: !tela.servico
                                rotulo: "Marca"
                                maximo: 60
                                sugestoes: tela.sugestoes.marcas
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                            Campo {
                                id: unidade
                                objectName: "campoUnidade"
                                rotulo: "Unidade"
                                maximo: 6
                                maiusculas: true
                                sugestoes: tela.sugestoes.unidades
                                acao: "baixo"
                                Layout.preferredWidth: 120
                                onEditado: tela.marcarAlterado()
                                onAcionado: escolherUnidade.abrirCom(unidade.texto, tela.aberturaDasPecas())
                            }
                            Campo {
                                id: categoria
                                corretor: "produto_salvar"
                                valorEnviado: d => d.categoria
                                rotulo: "Categoria"
                                dica: "Ex.: Freios, Suspensão"
                                maximo: 60
                                sugestoes: tela.sugestoes.categorias
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                            }
                        }
                        // Tamanhos e cores: cada um é um produto, com estoque próprio.
                        Linha {
                            visible: tela.temGrade
                            spacing: 12
                            Layout.fillWidth: true
                            Campo {
                                id: variacao
                                corretor: "produto_salvar"
                                valorEnviado: d => d.variacao
                                rotulo: "Tamanho ou cor deste"
                                maximo: 30
                                Layout.preferredWidth: 170
                                onEditado: tela.marcarAlterado()
                            }
                            ColumnLayout {
                                spacing: 5
                                Layout.fillWidth: true
                                Layout.alignment: Qt.AlignTop
                                Rotulo { text: "Na grade (toque para abrir)" }
                                Flow {
                                    spacing: 6
                                    Layout.fillWidth: true
                                    Repeater {
                                        model: tela.temGrade ? tela.ficha.gradeItens : []
                                        delegate: Rectangle {
                                            id: itemGrade
                                            required property var modelData
                                            readonly property bool este: modelData.id === tela.ficha.id
                                            radius: height / 2
                                            height: Tema.celular ? 42 : 36
                                            width: textoGrade.implicitWidth + 28
                                            color: este ? Tema.tinta : sobreGrade.hovered ? Tema.sombra(0.07) : Tema.papel
                                            Text {
                                                id: textoGrade
                                                anchors.centerIn: parent
                                                // H10 (7.2): os dados vão escapados (o texto é formatado).
                                                text: "<b>" + Tema.escapar(itemGrade.modelData.variacao || "—") + "</b>  " + Tema.escapar(itemGrade.modelData.estoque)
                                                      + " " + Tema.escapar(tela.ficha.unidade)
                                                textFormat: Text.StyledText
                                                color: itemGrade.este ? Tema.claro : Tema.tinta
                                                font.family: Tema.texto
                                                font.pixelSize: 15
                                            }
                                            HoverHandler { id: sobreGrade; cursorShape: Qt.PointingHandCursor }
                                            PressaoLinha { id: pressaoLinha1 }
                                            TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) tela.abrirOutro(itemGrade.modelData.id) } }
                                        }
                                    }
                                }
                            }
                        }
                        Botao {
                            visible: !tela.nova && !tela.servico
                            text: tela.temGrade ? "Mais um tamanho ou cor" : "Tem outros tamanhos ou cores?"
                            icone: "mais"
                            tipo: "discreto"
                            Layout.leftMargin: -10
                            onClicked: {
                                if (tela.alterado) {
                                    janela.avisar("Salve as alterações antes.", "info")
                                    return
                                }
                                varAtual.texto = ""
                                varNova.texto = ""
                                varAtual.erro = ""
                                varNova.erro = ""
                                painelVariacao.open()
                                if (tela.temGrade)
                                    varNova.focarSempre()
                                else
                                    varAtual.focarSempre()
                            }
                        }
                        Marcar {
                            id: ativo
                            visible: !tela.nova
                            text: "Peça ativa (aparece na busca e na venda)"
                            onToggled: tela.marcarAlterado()
                        }
                    }

                    Faixa {
                        visible: !tela.servico
                        titulo: "Aplicações"
                        subtitulo: "em quais carros esta peça serve"
                        Layout.fillWidth: true

                        RowLayout {
                            visible: aplicacoes.count > 0 && !Tema.estreito
                            spacing: 10
                            Layout.fillWidth: true
                            Rotulo { text: "Montadora"; Layout.preferredWidth: 150 }
                            Rotulo { text: "Modelo"; Layout.fillWidth: true }
                            Rotulo { text: "Motor"; Layout.preferredWidth: 104 }
                            Rotulo { text: "Ano de"; Layout.preferredWidth: 74 }
                            Rotulo { text: "Até"; Layout.preferredWidth: 74 }
                            Item { Layout.preferredWidth: 40 }
                        }
                        Repeater {
                            id: repAplicacoes
                            model: aplicacoes
                            delegate: LinhaAplicacao {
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
                        Nota {
                            visible: aplicacoes.count === 0
                            text: "Nenhum carro ainda. A busca do balcão usa esta lista: quem digitar “pastilha gol 2015” acha a peça."
                            Layout.fillWidth: true
                        }
                        Botao {
                            text: "Adicionar carro"
                            icone: "mais"
                            tipo: "secundario"
                            onClicked: tela.adicionarAplicacao()
                        }
                    }

                    Faixa {
                        visible: !tela.servico
                        titulo: "Equivalências"
                        subtitulo: "a mesma peça em outras marcas"
                        Layout.fillWidth: true

                        Repeater {
                            id: repEquivalentes
                            model: equivalentes
                            delegate: LinhaEquivalente {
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
                        Nota {
                            visible: equivalentes.count === 0
                            text: "Ex.: SKF BR-32206 para um rolamento FAG 32206A. A busca acha a peça por qualquer um desses códigos."
                            Layout.fillWidth: true
                        }
                        Botao {
                            text: "Adicionar equivalente"
                            icone: "mais"
                            tipo: "secundario"
                            onClicked: tela.adicionarEquivalente()
                        }
                    }

                    Faixa {
                        titulo: "Mais detalhes"
                        Layout.fillWidth: true

                        Linha {
                            spacing: 12
                            Layout.fillWidth: true
                            Campo {
                                id: peso
                                visible: !tela.servico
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
                                Layout.minimumWidth: 140
                                onEditado: tela.marcarAlterado()
                                onSaiu: tela.formatarCampo(descontoMaximo, "percentual")
                            }
                            Campo {
                                id: comissao
                                rotulo: "Comissão do vendedor"
                                sufixo: "%"
                                numerico: true
                                maximo: 8
                                Layout.fillWidth: true
                                Layout.minimumWidth: 176
                                onEditado: tela.marcarAlterado()
                                onSaiu: tela.formatarCampo(comissao, "percentual")
                            }
                        }
                        AreaTexto {
                            id: observacoes
                            corretor: "produto_salvar"
                            valorEnviado: d => d.observacoes
                            rotulo: "Observações"
                            dica: "Ex.: vem em par; conferir lado antes de vender"
                            Layout.fillWidth: true
                            onEditado: tela.marcarAlterado()
                        }
                    }
                }

                // ---------- Coluna da direita ----------
                ColumnLayout {
                    readonly property bool manterLargura: true
                    spacing: 14
                    // Dita, e não deixada para a grade: um texto comprido na outra coluna encolhia esta, e o que não
                    // encolhe aqui (as marcas, os preços) passava da borda do cartão.
                    Layout.fillWidth: !corpo.duasColunas
                    Layout.preferredWidth: corpo.duasColunas ? corpo.larguraDaDireita : -1
                    Layout.maximumWidth: corpo.duasColunas ? corpo.larguraDaDireita : Number.POSITIVE_INFINITY
                    Layout.alignment: Qt.AlignTop

                    Faixa {
                        titulo: "Preços"
                        corTitulo: Tema.verdeEscuro
                        Layout.fillWidth: true

                        Campo {
                            id: campoCusto
                            // OLHO-1 (decisão do proprietário, 25/11/2026): com o olho fechado, o custo
                            // some com o título, e o preço sobe para o lugar dele.
                            visible: tela.verCustos && !Tema.oculto
                            sensivel: true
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
                        Repeater {
                            id: repPrecos
                            model: tela.precos
                            delegate: LinhaPreco {
                                required property var modelData
                                visible: tabela === 1 || tela.mostrarOutros
                                tabela: modelData.tabela
                                nome: modelData.nome
                                lucroInicial: modelData.lucro
                                precoInicial: modelData.preco
                                readonly property var daTabela: tela.linhaGravada(modelData.tabela)
                                lucroDaTabela: daTabela.lucro
                                precoDaTabela: daTabela.preco
                                custoDaTabela: tela.custoGravado
                                gravada: !tela.nova
                                digitado: modelData.digitado || ""
                                custo: campoCusto.texto
                                verLucro: tela.verCustos
                                destaque: tabela === 1
                                Layout.fillWidth: true
                                Layout.topMargin: tabela === 2 ? 4 : 0
                                onEditado: {
                                    tela.conferirAcompanha()
                                    tela.marcarAlterado()
                                }
                            }
                        }
                        Nota {
                            visible: !tela.verCustos
                            // 016 T084 M2 (dono, 09/12): sem falar de custo nem de lucro, que o cliente lê do balcão.
                            text: "Mudar o preço de venda de uma peça já cadastrada pede a senha do gerente."
                            font.pixelSize: 14
                            Layout.fillWidth: true
                        }
                        // 016 T084 (dono, 09/12): sem a pista "Há valores escondidos pelo olho". O olho deixa a tela
                        // discreta diante do cliente, que não pode perceber que há custo e lucro escondidos.
                        Botao {
                            text: tela.mostrarOutros ? "Esconder outros preços" : "Outros preços"
                            icone: tela.mostrarOutros ? "cima" : "baixo"
                            tipo: "discreto"
                            Layout.leftMargin: -10
                            onClicked: tela.mostrarOutros = !tela.mostrarOutros
                        }
                        // 0.9.20 (dono, 20/12/2026): vem ligado na peça nova e desliga sozinho quando alguém digita um
                        // preço ou um lucro.
                        Marcar {
                            id: marcaAcompanha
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
                            visible: tela.verCustos && !Tema.oculto
                            text: tela.acompanha ? "Os preços seguem o lucro sugerido das tabelas."
                                  : "As tabelas não mexem nestes preços. Ligue para eles voltarem a seguir as tabelas."
                            font.pixelSize: 14
                            Layout.fillWidth: true
                        }
                        Nota {
                            objectName: "desfazerPreco"
                            // Quem não vê custos mudou um preço nesta ficha (também escrevendo o mesmo valor): salvar pede
                            // a senha do gerente. A saída, sem senha, é a marca acima.
                            visible: !tela.verCustos && !tela.nova && tela.acompanhaGravado && !tela.acompanha
                            text: "Não quer mudar o preço? Toque em “Acompanhar tabela principal” e ele continua como estava."
                            font.pixelSize: 14
                            Layout.fillWidth: true
                        }
                        Nota {
                            id: notaPrecosMudaram
                            readonly property bool ehAviso: true
                            readonly property var linhas: tela.precosQueMudaram.filter(x => !x.custo || (tela.verCustos && !Tema.oculto))
                            ProtecaoAviso { parent: rolagem.contentItem; limite: notaPrecosMudaram }
                            objectName: "precosQueMudaram"
                            visible: linhas.length > 0
                            text: "Mudou no cadastro enquanto esta ficha estava aberta:\n"
                                  + linhas.map(x => x.nome + (x.antes === x.depois ? "" : ": " + x.antes + " → " + x.depois)).join("\n")
                            font.pixelSize: 14
                            Layout.fillWidth: true
                        }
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
                            visible: emOferta.checked
                            spacing: 12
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
                            font.pixelSize: 14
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

                    Faixa {
                        visible: !tela.servico
                        titulo: "Estoque"
                        Layout.fillWidth: true

                        RowLayout {
                            visible: !tela.nova
                            spacing: 14
                            Layout.fillWidth: true
                            ColumnLayout {
                                spacing: 0
                                Layout.fillWidth: true
                                Text {
                                    text: tela.ficha ? tela.ficha.estoque + " " + tela.ficha.unidade : ""
                                    textFormat: Text.PlainText
                                    color: tela.ficha && tela.ficha.estoqueValor <= 0 ? Tema.vermelho : Tema.tinta
                                    font.family: Tema.texto
                                    font.weight: Font.Bold
                                    font.pixelSize: 38
                                    // Um número grande diminui a letra em vez de passar da borda do cartão.
                                    fontSizeMode: Text.HorizontalFit
                                    minimumPixelSize: 14
                                    Layout.fillWidth: true
                                }
                                Nota {
                                    text: "na prateleira, pelo sistema"
                                    font.pixelSize: 14
                                    Layout.fillWidth: true
                                }
                            }
                            Botao {
                                text: "Ajustar"
                                icone: "ajuste"
                                tipo: "secundario"
                                // R8-N5: na peça juntada o estoque está na que ficou (a nota diz onde contar).
                                visible: !!tela.ficha && !tela.ficha.juntadaCom
                                onClicked: {
                                    if (tela.alterado) {
                                        janela.avisar("Salve as alterações antes de ajustar o estoque.", "info")
                                        return
                                    }
                                    ajusteEstoque.abrirCom(tela.ficha.id, tela.ficha.estoque, tela.ficha.unidade)
                                }
                            }
                        }
                        Linha {
                            spacing: 12
                            Layout.fillWidth: true
                            Campo {
                                id: estoqueInicial
                                visible: tela.nova
                                rotulo: "Estoque inicial"
                                sufixo: unidade.texto
                                numerico: true
                                maximo: 14
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                                onSaiu: tela.formatarCampo(estoqueInicial, "quantidade")
                            }
                            Campo {
                                id: estoqueMinimo
                                rotulo: "Estoque mínimo"
                                sufixo: unidade.texto
                                numerico: true
                                maximo: 14
                                Layout.fillWidth: true
                                onEditado: tela.marcarAlterado()
                                onSaiu: tela.formatarCampo(estoqueMinimo, "quantidade")
                            }
                        }
                        Campo {
                            id: local
                            corretor: "produto_salvar"
                            valorEnviado: d => d.local
                            rotulo: "Local na prateleira"
                            dica: "Ex.: Corredor B, prateleira 3"
                            maximo: 40
                            sugestoes: tela.sugestoes.locais
                            Layout.fillWidth: true
                            onEditado: tela.marcarAlterado()
                        }
                        Rotulo {
                            visible: tela.ficha && tela.ficha.fornecedores && tela.ficha.fornecedores.length > 0
                            text: "Código nos fornecedores"
                            Layout.topMargin: 4
                        }
                        // 16/11/2026: o código de cada fornecedor é editável aqui (só o código: o fornecedor e o
                        // fator ficam), e grava com o Salvar da peça. Nunca vai para o código original.
                        Repeater {
                            id: repFornecedores
                            model: tela.ficha && tela.ficha.fornecedores ? tela.ficha.fornecedores : []
                            delegate: Rectangle {
                                id: faixaDaLista
                                required property var modelData
                                property alias campoCodigo: campoCodigoFornecedor
                                Layout.fillWidth: true
                                required property int index
                                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                                readonly property bool par: (index + 1) % 2 === 0
                                color: Tema.faixa(faixaDaLista.par)
                                palette.window: Tema.superficie(color)
                                radius: Tema.raioCampo
                                implicitHeight: conteudoDaFaixa.implicitHeight + 8
                                implicitWidth: conteudoDaFaixa.implicitWidth + 16
                                // O fornecedor (e a caixa) em cima, inteiro: quebra a linha, nunca corta (M-1 da
                                // revisão do Fable). O campo do código embaixo, na largura da faixa: cabe mais do
                                // código, e o erro dele cabe embaixo sem empurrar o nome (B-5).
                                ColumnLayout {
                                    id: conteudoDaFaixa
                                    x: 8
                                    y: 4
                                    width: faixaDaLista.width - 16
                                    spacing: 4
                                    Nota {
                                        text: faixaDaLista.modelData.fornecedor + (faixaDaLista.modelData.fator !== "1" ? "  ·  caixa com " + faixaDaLista.modelData.fator : "")
                                        font.pixelSize: 14
                                        elide: Text.ElideNone
                                        wrapMode: Text.Wrap
                                        Layout.fillWidth: true
                                    }
                                    Campo {
                                        id: campoCodigoFornecedor
                                        dica: "Código"
                                        maximo: 60
                                        Layout.fillWidth: true
                                        onEditado: tela.marcarAlterado()
                                        // O começo do código à vista (o campo mostraria o fim de um código comprido).
                                        Component.onCompleted: {
                                            texto = faixaDaLista.modelData.codigo
                                            entrada.cursorPosition = 0
                                        }
                                    }
                                }
                            }
                        }
                    }

                    Faixa {
                        titulo: "Fiscal"
                        subtitulo: "para a nota"
                        Layout.fillWidth: true

                        Pilulas {
                            nome: "Imposto"
                            pequenas: true
                            modelo: tela.servico
                                    ? [{ id: "servico", nome: "ISS" }, { id: "pis", nome: "PIS/Cofins" }]
                                    : [{ id: "icms", nome: "ICMS" }, { id: "pis", nome: "PIS/Cofins" }, { id: "ipi", nome: "IPI" },
                                       { id: "combustivel", nome: "Combustível" }]
                            atual: tela.blocoFiscal
                            onEscolhido: (id) => tela.blocoFiscal = id
                        }

                        // ---------- ICMS ----------
                        ColumnLayout {
                            visible: tela.blocoFiscal === "icms"
                            spacing: 12
                            Layout.fillWidth: true
                            Linha {
                                spacing: 12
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
                                implicitHeight: textoFiscal.implicitHeight + 22
                                Layout.fillWidth: true
                                ColumnLayout {
                                    id: textoFiscal
                                    x: 12
                                    y: 11
                                    width: parent.width - 24
                                    spacing: 4
                                    Text {
                                        // C-M7 da R1: sem regra, o CSOSN e o CFOP ficam a definir (o Rustinho não presume).
                                        text: !tela.tributacao ? ""
                                              : !tela.tributacao.decidido ? "Venda no estado: CSOSN e CFOP a definir (com o contador)"
                                              : "Venda no estado: CSOSN " + tela.tributacao.csosn + " · CFOP " + tela.tributacao.cfop
                                                + (tela.tributacao.automatico ? "  (automático)" : "")
                                        textFormat: Text.PlainText
                                        color: Tema.tinta
                                        font.family: Tema.texto
                                        font.weight: Font.DemiBold
                                        font.pixelSize: 15
                                        wrapMode: Text.WordWrap
                                        Layout.fillWidth: true
                                    }
                                    Nota {
                                        text: tela.tributacao ? (tela.tributacao.alerta !== "" ? tela.tributacao.alerta : tela.tributacao.explicacao) : ""
                                        color: tela.tributacao && tela.tributacao.alerta !== "" ? Tema.vermelho : Tema.tintaSuave
                                        font.pixelSize: 14
                                        Layout.fillWidth: true
                                    }
                                }
                            }
                        }

                        // ---------- PIS e Cofins ----------
                        ColumnLayout {
                            visible: tela.blocoFiscal === "pis"
                            spacing: 12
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
                                spacing: 12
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
                                spacing: 12
                                Layout.fillWidth: true
                                CampoNumero { id: cofinsAliquota; rotulo: "Cofins"; sufixo: "%"; tipoNumero: "percentual"; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: cofinsValor; rotulo: "Cofins por unidade"; prefixo: "R$"; tipoNumero: "dinheiro"; onEditado: tela.marcarAlterado() }
                            }
                            CampoNumero { id: naturezaReceita; rotulo: "Natureza da receita"; dica: "3 números"; tipoNumero: ""; onEditado: tela.marcarAlterado() }
                        }

                        // ---------- IPI ----------
                        ColumnLayout {
                            visible: tela.blocoFiscal === "ipi"
                            spacing: 12
                            Layout.fillWidth: true
                            Nota {
                                text: "Só para quem fabrica ou importa. Loja de revenda normalmente deixa “Sem IPI”."
                                font.pixelSize: 14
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
                                spacing: 12
                                Layout.fillWidth: true
                                CampoNumero { id: ipiAliquota; rotulo: "IPI"; sufixo: "%"; tipoNumero: "percentual"; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: ipiValor; rotulo: "Ou valor fixo"; prefixo: "R$"; tipoNumero: "dinheiro"; onEditado: tela.marcarAlterado() }
                            }
                            Linha {
                                spacing: 12
                                Layout.fillWidth: true
                                CampoNumero { id: ipiEnquadramento; rotulo: "Enquadramento"; dica: "Ex.: 999"; tipoNumero: ""; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: ipiSelo; rotulo: "Selo"; numerico: false; tipoNumero: ""; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: ipiSeloQuantidade; rotulo: "Qtde. de selos"; tipoNumero: ""; onEditado: tela.marcarAlterado() }
                            }
                        }

                        // ---------- Combustível e lubrificante ----------
                        ColumnLayout {
                            visible: tela.blocoFiscal === "combustivel"
                            spacing: 12
                            Layout.fillWidth: true
                            Nota {
                                text: "Para óleo, lubrificante e combustível (a nota pede o código ANP)."
                                font.pixelSize: 14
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
                                spacing: 12
                                Layout.fillWidth: true
                                CampoNumero { id: glp; rotulo: "GLP"; sufixo: "%"; tipoNumero: "percentual"; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: gnNacional; rotulo: "Gás natural"; sufixo: "%"; tipoNumero: "percentual"; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: gnImportado; rotulo: "GN importado"; sufixo: "%"; tipoNumero: "percentual"; onEditado: tela.marcarAlterado() }
                            }
                            Linha {
                                spacing: 12
                                Layout.fillWidth: true
                                CampoNumero { id: valorPartida; rotulo: "Valor da partida"; prefixo: "R$"; tipoNumero: "dinheiro"; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: codif; rotulo: "CODIF"; tipoNumero: ""; onEditado: tela.marcarAlterado() }
                            }
                            Linha {
                                spacing: 12
                                Layout.fillWidth: true
                                CampoNumero { id: temperatura; rotulo: "Qtde. temp. ambiente"; tipoNumero: "quantidade"; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: biodiesel; rotulo: "Mistura de biodiesel"; sufixo: "%"; tipoNumero: "percentual"; onEditado: tela.marcarAlterado() }
                            }
                            Linha {
                                spacing: 12
                                Layout.fillWidth: true
                                CampoNumero { id: cide; rotulo: "CIDE por unidade"; prefixo: "R$"; tipoNumero: "dinheiro"; onEditado: tela.marcarAlterado() }
                                Item { Layout.fillWidth: true }
                            }
                            Rotulo { text: "Origem do combustível"; Layout.topMargin: 2 }
                            Marcar {
                                id: importado
                                text: "Importado"
                                onToggled: tela.marcarAlterado()
                            }
                            Linha {
                                spacing: 12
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
                            spacing: 12
                            Layout.fillWidth: true
                            Linha {
                                spacing: 12
                                Layout.fillWidth: true
                                CampoNumero { id: servicoCodigo; rotulo: "Código do serviço"; dica: "Ex.: 14.01"; numerico: false; tipoNumero: ""; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: cnae; rotulo: "CNAE"; dica: "7 números"; tipoNumero: ""; onEditado: tela.marcarAlterado() }
                                CampoNumero { id: issAliquota; rotulo: "ISS"; sufixo: "%"; tipoNumero: "percentual"; onEditado: tela.marcarAlterado() }
                            }
                            Linha {
                                spacing: 12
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

                    Faixa {
                        visible: !tela.nova
                        titulo: "Histórico"
                        espacamento: 10
                        Layout.fillWidth: true

                        Repeater {
                            model: tela.ficha ? tela.ficha.historico : []
                            delegate: Rectangle {
                                id: faixaDaLista2
                                required property var modelData
                                Layout.fillWidth: true
                                required property int index
                                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                                readonly property bool par: (index + 1) % 2 === 0
                                color: Tema.faixa(faixaDaLista2.par)
                                palette.window: Tema.superficie(color)
                                radius: Tema.raioCampo
                                implicitHeight: conteudoDaFaixa2.implicitHeight + 8
                                implicitWidth: conteudoDaFaixa2.implicitWidth + 16
                                ColumnLayout {
                                    id: conteudoDaFaixa2
                                    x: 8
                                    y: 4
                                    width: faixaDaLista2.width - 16
                                    spacing: 1
                                    Text {
                                        text: tela.dataHora(modelData.quando) + " · " + (modelData.usuario || "alguém") + " " + modelData.descricao
                                        textFormat: Text.PlainText
                                        color: Tema.tintaDaFaixa(faixaDaLista2.par)
                                        font.family: Tema.texto
                                        font.weight: Font.DemiBold
                                        font.pixelSize: 14
                                        wrapMode: Text.WordWrap
                                        Layout.fillWidth: true
                                    }
                                    Repeater {
                                        model: modelData.detalhes
                                        delegate: Nota {
                                            required property string modelData
                                            text: modelData
                                            font.pixelSize: 14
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
    }

    EscolherUnidade {
        id: escolherUnidade
        onEscolhida: (sigla) => {
            if (unidade.texto !== sigla) {
                unidade.texto = sigla
                tela.marcarAlterado()
            }
            unidade.erro = ""
            const s = Api.chamar("produto_sugestoes")
            if (s.ok)
                tela.sugestoes = s.dados
        }
    }

    Painel {
        id: painelVariacao
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Tamanho ou cor"
        contentItem: ColumnLayout {
            spacing: 14
            Nota {
                text: "O novo copia tudo deste (preços, fiscal, carros), com código próprio e estoque zero. Cada tamanho ou cor tem o seu estoque."
                font.pixelSize: 15
                Layout.fillWidth: true
            }
            Campo {
                id: varAtual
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
                corretor: "produto_variacao_criar"
                valorEnviado: d => d.nova
                rotulo: "Novo tamanho ou cor"
                dica: "Ex.: M, 40, Azul G"
                maximo: 30
                Layout.fillWidth: true
                onConfirmado: tela.criarVariacao()
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { text: "Criar"; icone: "mais"; onClicked: tela.criarVariacao() }
            }
        }
    }

    AjusteEstoque {
        id: ajusteEstoque
        onAjustado: (fichaNova) => {
            tela.preencher(fichaNova)
            janela.avisar("Estoque ajustado para " + fichaNova.estoque + " " + fichaNova.unidade + ".", "ok")
        }
    }

    Component.onCompleted: carregar()
    StackView.onActivated: {
        if (janela && janela.retornandoDeF11)
            return
        if (guiarAoAbrir) {
            // T081 F3: rascunho retomado: a guia acende no que falta; sem pendência, cursor no fim do nome.
            guiarAoAbrir = false
            Qt.callLater(() => {
                if (!janela.iniciarValidacaoProgressiva(tela, tela.pendenciasDeValidacao))
                    nome.focarNoFim()
            })
            return
        }
        if (nova)
            nome.focar()
        else
            rolagem.forceActiveFocus()
    }
}
