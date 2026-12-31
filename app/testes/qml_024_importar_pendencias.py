#!/usr/bin/env python3
"""024 T119 (02b §7.5 a §7.8 e §10): a aba "Pendências de identificação" da importação, no programa de verdade (o Main, a tela
de Peças, a janelinha, a senha do gerente e o Api), com o núcleo de mentira da bancada da importação (qml_024_importar.py).

Que o núcleo decide igual pela aba e pelo assistente, e que todo campo lido aqui existe na resposta dele, é provado no núcleo
de verdade: nucleo/tests/pendencias_024_t119.rs.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_importar_pendencias.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import qml_024_importar as importar  # noqa: E402

CENA = importar.COMUM + r"""
    readonly property var pastilhas: [{id: "p1", codigo: "0142", nome: "Pastilha dianteira Gol", marca: "Fras-le", codigoBarras: ""},
                                      {id: "p2", codigo: "0201", nome: "Pastilha traseira Gol", marca: "Cobreq", codigoBarras: ""}]
    // Três da pessoa e uma do gerente. A primeira tem duas peças parecidas no cadastro.
    function encher(n) {
        const l = [{id: "a", item: "PAST FREIO GOL", codigo: "FR-0142", fornecedor: "Serra Distribuidora", nota: "9431", candidatos: pastilhas},
                   {id: "b", item: "FILTRO OLEO", codigo: "FO-108", fornecedor: "Auto Sul", nota: "9428"},
                   {id: "g", item: "COXIM", codigo: "CX-1", fornecedor: "Auto Sul", nota: "9428", destino: "gerente"},
                   {id: "c", item: "CORREIA 6PK", codigo: "CR-6", fornecedor: "Correias do Sul", nota: "9440"}]
        for (let k = l.length - 1; k < (n || 0); k++)
            l.push({id: "x" + k, item: "ITEM " + k, codigo: "K-" + k, fornecedor: "Auto Sul", nota: "9500"})
        Sistema.pendentes = l
    }
    function pendencias() { return achar("pendenciasDaImportacao") }
    function lista() { return achar("listaDePendencias") }
    function linhaAVista(l) { const y = l.currentItem ? l.currentItem.mapToItem(l, 0, 0).y : -1000; return y >= -1 && y < l.height - 20 }
    function itens() { return pendencias().linhas.map(l => l.item) }
    function campo(nome) { return achar(nome) }
    function esperarACalma() { tryVerify(() => pendencias().podeAgir, 2000, "a troca de passo não acabou"); parar() }
    // A janelinha aberta na aba, com a lista lida.
    function naAba(n) {
        if (n !== 0)
            encher(n)
        w.avisosDoAbismo.esvaziar()
        abrir(); j.irParaAba("pendencias")
        tryVerify(() => pendencias() && pendencias().lida, 2000, "não leu a lista")
        pendencias().folga = 400
        wait(30)
    }
    // 023: o que a aba disse, no abismo; dentro da janelinha, nada se repete.
    function recado() {
        compare(achar("recadoDasPendencias"), null, "DISSE_DUAS_VEZES")
        return noAbismo().map(a => a.texto).join("\n")
    }
    function calar() { w.avisosDoAbismo.esvaziar() }
    function abrirItem(i) {
        // No vão a janelinha é mais baixa: a pessoa rola a lista até a linha.
        esperarACalma(); lista().positionViewAtIndex(i, ListView.Contain); wait(20); mouseClick(lista().itemAtIndex(i), 60, 12)
        tryCompare(pendencias(), "passo", "associar", 1000); esperarACalma()
    }
    function noCadastro(i) { abrirItem(i); clicar(achar("usarDadosDoXml")); tryCompare(pendencias(), "passo", "cadastrar", 1000); wait(30); esperarACalma() }
    function escrever(nome, texto) {
        tryVerify(() => achar(nome), 2000, "sem " + nome)
        const c = achar(nome); c.focarSempre(); c.entrada.selectAll(); keyClick(Qt.Key_Delete)
        for (const l of texto) keyClick(l)
        compare(c.texto, texto)
    }
    function resolvidos() { return Sistema.pedidos("xml_pendencia_resolver") }
    function daAba() { const t = guardado(); return t ? t.estado.pendencias : null }
    function buscaGuardada() { return Sistema.lembrancas["busca/ImportarCadastros"]?.textos["pendencias/pecas"] || "" }
    function abas() { return todos(achar("abasDaImportacao"), i => i.ativa !== undefined && i.modelData !== undefined && aVista(i)) }
    function escolherAba(texto) {
        tryVerify(() => pendenciasLidas(), 2000, "a aba ainda não leu")
        wait(30); clicar(abas().find(i => i.modelData.nome.startsWith(texto)))
        tryCompare(j, "aba", texto === "Trazer" ? "cadastros" : "pendencias", 1000)
    }
    function pendenciasLidas() { return findChild(j.contentItem, "pendenciasDaImportacao").lida }
    function nomesDasAbas() { return abas().map(i => i.modelData.nome) }
    // Os avisos que a aba manda, como ela os manda: [texto, tipo, opções].
    QtObject {
        id: ouvinte
        property var ditos: []
        property var janelinhasAbertas: []
        function avisar(texto, tipo, opcoes) { ditos.push([texto, tipo, opcoes]) }
    }
    function avisosDe(f) {
        const quem = ServicosDaTela._atendente
        ouvinte.ditos = []; ouvinte.janelinhasAbertas = w.janelinhasAbertas; ServicosDaTela._atendente = ouvinte
        f(); wait(50)
        ServicosDaTela._atendente = quem
        return ouvinte.ditos
    }
    // Outra sessão: a tela de agora some, e a pessoa continua dos Rascunhos.
    function outraSessao() {
        const id = Object.keys(Sistema.rascunhos)[0]
        abrirTela("TelaPecas")
        w.avisosDoAbismo.esvaziar()
        Sistema.chamados = []
        w.retomarTrabalho({id: id})
        tela = pilha().currentItem; j = continuada(tela)
    }

    // ---- A lista (P47) ----
    // A senha vem antes de tudo, também das pendências: nem as abas nem o número aparecem, e nada é lido.
    function test_a01_a_senha_vem_antes_das_abas() {
        Sistema.gerente = false; encher()
        j.abrirCom()
        tryVerify(() => temTexto("Importar cadastros: autorize o acesso"), 2000)
        compare([achar("abasDaImportacao"), achar("pendenciasDaImportacao"), Sistema.pedidos("xml_pendencias_pagina").length], [null, null, 0], "ANTES_DA_SENHA")
        verify(!temTexto("Pendências de identificação"))
        digitarSenha()
        tryVerify(() => nomesDasAbas().includes("Pendências de identificação · 3"), 2000, nomesDasAbas().join(" | "))
        compare(j.aba, "cadastros", "a importação não abre mais nos arquivos")
        verify(achar("escolherArquivos").activeFocus, "a lista das pendências tomou o cursor")
    }
    // O número é o do aviso e o do selo: sem as do gerente. Com zero, nenhum número.
    function test_a02_o_numero_na_aba() {
        naAba(); compare(nomesDasAbas(), ["Trazer cadastros", "Pendências de identificação · 3"])
        compare(itens(), ["PAST FREIO GOL", "FILTRO OLEO", "CORREIA 6PK"], "DO_GERENTE_NA_LISTA")
        compare(dito("comOGerente"), "1 espera uma escolha, em Diferenças entre caixas.")
        Sistema.pendentes = Sistema.pendentes.concat([Object.assign({}, Sistema.pendentes[2], {id: "g2"})])
        pendencias().ler(); compare(dito("comOGerente"), "2 esperam uma escolha, em Diferenças entre caixas.")
        Sistema.pendentes = []; pendencias().ler(); wait(30)
        compare(nomesDasAbas(), ["Trazer cadastros", "Pendências de identificação"], "NUMERO_ZERO")
        compare([achar("comOGerente"), achar("quadroDasPendencias"), achar("abrirPendencia"), achar("abrirAssistente"), achar("buscaDasPendencias")], [null, null, null, null, null])
        verify(temTexto("Nenhuma pendência") && temTexto("Tudo o que veio nos XMLs já virou peça."))
    }
    function test_a03_a_linha_diz_de_onde_veio() {
        naAba()
        const l = lista().itemAtIndex(0), t = todos(l, i => typeof i.text === "string" && aVista(i)).map(i => i.text)
        for (const parte of ["PAST FREIO GOL", "FR-0142", "Serra Distribuidora", "NF 9431"])
            verify(t.some(x => x.indexOf(parte) >= 0), "falta " + parte + ": " + t.join(" | "))
        verify(!textos().some(x => x.indexOf("›") >= 0))
        const nome = findChild(l, "alvoDaLinha").Accessible.name
        for (const parte of ["PAST FREIO GOL", "FR-0142", "Serra Distribuidora", "9431"])
            verify(nome.indexOf(parte) >= 0, "o leitor de tela não ouve " + parte + ": " + nome)
    }
    // 2.000 pendências: só as páginas perto da vista são lidas, e só as linhas à vista e mais um pouco existem. O resto vem
    // sozinho quando a pessoa chega perto do fim, sem botão.
    function test_a04_duas_mil_pendencias() {
        naAba(2000)
        compare(Sistema.pedidos("xml_pendencias_pagina").pop().dados.quantidade, 100)
        verify(pendencias().linhas.length <= 200, "leu tudo de uma vez: " + pendencias().linhas.length)
        const criadas = todos(lista().contentItem, i => i.pendencia !== undefined).length
        verify(criadas >= 5 && criadas <= 25, "linhas criadas: " + criadas)
        compare(nomesDasAbas()[1], "Pendências de identificação · 2000")
        verify(!textos().some(t => t.indexOf("arregar mais") >= 0))
        let antes = pendencias().linhas.length
        for (let v = 0; v < 3; v++) {
            lista().positionViewAtEnd()
            tryVerify(() => pendencias().linhas.length > antes, 2000, "PAROU_DE_LER")
            antes = pendencias().linhas.length; wait(20)
        }
        compare(new Set(pendencias().linhas.map(l => l.id)).size, antes, "linha repetida")
        // Quem desceu pela roda, com a linha atual lá em cima, continua onde está quando o resto chega.
        compare(lista().currentIndex, 0); wait(600); verify(lista().contentY > 90 * Tema.medida.linhaDupla, "VOLTOU_SOZINHA " + lista().contentY)
        // Quem anda até longe e resolve uma não volta ao começo.
        lista().irParaLinha(250); tryVerify(() => linhaAVista(lista()), 3000); wait(200); const onde = lista().contentY, nome = pendencias().linhas[250].item
        pendencias().ler(); wait(30)
        compare([lista().currentIndex, pendencias().linhas[250].item, Math.round(lista().contentY - onde)], [250, nome, 0], "PERDEU_O_LUGAR")
        verify(todos(lista().contentItem, i => i.pendencia !== undefined).length <= 25)
        // Uma de cima foi resolvida por outro caixa: o cursor continua no mesmo item, no mesmo lugar da tela.
        const y = lista().currentItem.mapToItem(lista(), 0, 0).y
        Sistema.pendentes = Sistema.pendentes.filter(p => p.id !== "x10"); pendencias().ler(); wait(30)
        compare([lista().currentIndex, pendencias().linhas[lista().currentIndex].item], [249, nome], "O_CURSOR_MUDOU_DE_ITEM")
        verify(Math.abs(lista().currentItem.mapToItem(lista(), 0, 0).y - y) <= Tema.medida.linhaDupla + 1, "a lista pulou")
    }
    // A busca é a do núcleo, no cadastro inteiro: acha a que ainda não veio para a tela.
    function test_a05_a_busca_e_a_do_nucleo() {
        naAba(2000)
        const b = achar("buscaDasPendencias"); b.focarSempre()
        for (const l of "ITEM 1999") keyClick(l)
        tryVerify(() => itens().length === 1 && itens()[0] === "ITEM 1999", 2000, "NAO_ACHOU")
        compare(Sistema.pedidos("xml_pendencias_pagina").pop().dados.busca, "ITEM 1999")
        compare(nomesDasAbas()[1], "Pendências de identificação · 2000", "o número não é o da busca")
        verify(b.entrada.activeFocus, "a lista tomou o cursor de quem escreve")
        // Pelo fornecedor também; e, sem achar, diz o que foi procurado.
        escrever("buscaDasPendencias", "Correias do Sul"); tryVerify(() => itens().join() === "CORREIA 6PK", 2000)
        escrever("buscaDasPendencias", "zzz"); tryVerify(() => temTexto("Nada encontrado"), 2000)
        verify(temTexto("Nenhum item tem \"zzz\" na peça, no código ou no fornecedor.") && achar("buscaDasPendencias"), "sem como limpar a busca")
    }
    // O Enter na busca nunca abre a linha da busca de antes; as setas andam na lista sem tirar o cursor do campo.
    function test_a06_o_enter_da_busca() {
        naAba()
        const b = achar("buscaDasPendencias"); b.focarSempre()
        for (const l of "CORREIA") keyClick(l)
        keyClick(Qt.Key_Return)
        compare(Sistema.pedidos("xml_pendencia_abrir").length, 0, "ABRIU_A_DE_ANTES")
        tryVerify(() => itens().join() === "CORREIA 6PK", 1000)
        keyClick(Qt.Key_Return); compare(Sistema.pedidos("xml_pendencia_abrir").map(c => c.dados.id), ["c"])
        tryCompare(pendencias(), "passo", "associar"); esperarACalma()
        keyClick(Qt.Key_Escape); esperarACalma(); escrever("buscaDasPendencias", " "); keyClick(Qt.Key_Backspace)
        tryVerify(() => itens().length === 3, 1000); b.focarSempre()
        keyClick(Qt.Key_Down); compare([lista().currentIndex, b.entrada.activeFocus], [1, true])
        keyClick(Qt.Key_Up); keyClick(Qt.Key_Up); compare(lista().currentIndex, 0)
        keyClick(Qt.Key_Down); keyClick(Qt.Key_Return); compare(Sistema.pedidos("xml_pendencia_abrir").pop().dados.id, "b")
    }
    // A leitura que falha é dita com um caminho, e a tela não fica vazia dizendo que não há nada.
    function test_a07_a_leitura_que_falha() {
        encher(); abrir()
        Sistema.recusas = {xml_pendencias_pagina: {ok: false, erro: "Não foi possível abrir as pendências agora.", campo: null}}
        j.irParaAba("pendencias"); wait(50)
        // A que já tinha sido lida ao abrir continua à vista.
        compare([dito("erroDasPendencias"), itens().length], ["Não foi possível abrir as pendências agora.", 3], "ESCONDEU_O_QUE_JA_LEU")
        j.close(); wait(100)
        Sistema.recusas = {xml_pendencias_pagina: {ok: false, erro: "Não foi possível abrir as pendências agora.", campo: null}}
        abrir(); j.aba = "pendencias"; wait(50)
        verify(!temTexto("Nenhuma pendência"), "DISSE_QUE_NAO_HA")
        clicar(achar("tentarLerDeNovo")); wait(50)
        compare([dito("erroDasPendencias"), itens().length], ["", 3])
    }

    // ---- Associar (P48) ----
    function test_b01_associar_a_uma_candidata() {
        naAba(); abrirItem(0)
        compare(dito("deOndeVeio"), "NF 9431  ·  Serra Distribuidora  ·  PAST FREIO GOL")
        compare(dito("porQueEspera"), "O código do fornecedor é o código original de uma peça cadastrada: confira se é ela.")
        verify(dito("quantoVeio").startsWith("Código FR-0142  ·  10 UN  ·  R$ "), dito("quantoVeio"))
        const c = achar("listaDeCandidatas"); compare(c.count, 2); verify(c.activeFocus || c.currentItem.activeFocus || nomeDoCursor().indexOf("Pastilha") >= 0, nomeDoCursor())
        compare(resolvidos().length, 0, "abrir já decidiu")
        // O duplo clique associa uma vez só.
        mouseDoubleClickSequence(c.itemAtIndex(1), 60, 12); wait(50)
        const r = resolvidos(); compare(r.length, 1, "ASSOCIOU_DUAS_VEZES")
        compare(Object.keys(r[0].dados).sort(), ["acao", "chaveOperacao", "id", "impressao", "produtoId"], "REGRA_NA_TELA")
        compare([r[0].dados.id, r[0].dados.acao, r[0].dados.produtoId, r[0].dados.impressao], ["a", "ligar", "p2", "a-1"])
        compare([pendencias().passo, itens(), recado()], ["lista", ["FILTRO OLEO", "CORREIA 6PK"], "FR-0142 ligado a Pastilha traseira Gol."])
        compare(nomesDasAbas()[1], "Pendências de identificação · 2")
        tryVerify(() => nomeDoCursor().indexOf("FILTRO OLEO") >= 0, 1000, "o cursor não foi para a próxima: " + nomeDoCursor())
        // O clique que sobrou do duplo não abriu a linha que apareceu no lugar.
        compare(Sistema.pedidos("xml_pendencia_abrir").length, 1, "ABRIU_A_QUE_APARECEU")
    }
    // Quem liga ou não o código é o núcleo: a frase diz o que ele fez.
    function test_b02_a_frase_e_a_do_que_o_nucleo_fez() {
        for (const [ligacao, frase] of [["ja_ligado", "FR-0142 ligado a Pastilha dianteira Gol."],
                                        ["codigo_nao_ligado", "PAST FREIO GOL é Pastilha dianteira Gol. O código FR-0142 serve a mais de uma peça e ficou sem ligar."],
                                        ["codigo_de_outra_peca", "PAST FREIO GOL é Pastilha dianteira Gol. O código FR-0142 continua na outra peça."],
                                        ["sem_codigo", "PAST FREIO GOL é Pastilha dianteira Gol."]]) {
            naAba(); Sistema.pendentes = Sistema.pendentes.map(p => Object.assign({}, p, {ligacao: ligacao}))
            abrirItem(0); mouseClick(achar("listaDeCandidatas").itemAtIndex(0), 60, 12); wait(50)
            compare(recado(), frase, ligacao)
            j.close(); wait(100)
        }
    }
    // O código que passou de uma peça para outra: a tela diz de qual ele saiu.
    function test_b06_de_que_peca_o_codigo_saiu() {
        naAba(); Sistema.pendentes = Sistema.pendentes.map(p => Object.assign({}, p, {saiuDe: "Pastilha traseira Gol"}))
        abrirItem(0); mouseClick(achar("listaDeCandidatas").itemAtIndex(0), 60, 12); wait(50)
        compare(recado(), "FR-0142 ligado a Pastilha dianteira Gol. Antes, ele era de Pastilha traseira Gol.")
    }
    // Sem peça parecida, o caminho é cadastrar: o cursor já está nele, e associar continua a um clique.
    function test_tel24_termo_da_descricao_data() {
        return [{tag:"preposicao",texto:"DE PASTILHA NOVA",busca:"pastilha"},
                {tag:"acentos",texto:"  DA\tVÁLVULA\nAZUL ",busca:"válvula"},
                {tag:"curtos",texto:"DE A OS",busca:""}]
    }
    function test_tel24_termo_da_descricao(d) {
        encher()
        Sistema.pendentes[1].item=d.texto
        naAba(0)
        abrirItem(1)
        clicar(achar("escolherPecaExistente"))
        tryVerify(()=>w.janelinhasAbertas.length===2)
        const e=w.janelinhasAbertas[1]
        compare(e.itensDe,d.busca)
        compare(e.referencia,d.texto)
        compare(resolvidos().length,0)
    }
    function test_tel24_falha_nao_reutiliza_resultado() {
        naAba()
        abrirItem(1)
        Sistema.pecas=[{id:"p9",codigo:"A",nome:"Filtro",marca:"",aplicacao:"",estoque:"1",preco:"10,00",unidade:"UN"}]
        clicar(achar("escolherPecaExistente"))
        tryVerify(()=>w.janelinhasAbertas.length===2)
        const e=w.janelinhasAbertas[1]
        tryCompare(e.itens,"length",1)
        const termo=e.itensDe
        e.close()
        tryVerify(()=>!e.visible)
        Sistema.emCurso=true
        try {
            e.abrirCom("Outra linha",termo)
            e.escolher(0)
            compare(e.itens.length,0,"a nova busca falhou")
            compare(resolvidos().length,0)
        } finally {
            Sistema.emCurso=null
        }
        e.abrirCom("Busca digitada","DE PASTILHA")
        compare(e.itensDe,"DE PASTILHA")
        const campo=todos(e.contentItem,i=>i.dica==="Qualquer código, nome, modelo, marca ou carro")[0]
        verify(!!campo)
        campo.texto="Outra peça"
        campo.editado()
        e.escolher(0)
        compare(e.itensDe,"Outra peça","o clique antes do fim da nova busca não liga a peça anterior")
        compare(resolvidos().length,0)
        Sistema.emCurso=true
        try {
            e.abrirCom("Outra linha sem descrição","")
            verify(!todos(e.contentItem,i=>i.visible && String(i.text).includes("Cadastrar nova")).length,
                   "falha de busca não significa que a peça precisa ser cadastrada")
        } finally {
            Sistema.emCurso=null
        }
        campo.confirmado()
        compare(e.itens.length,1,"Enter repete a pesquisa vazia que falhou")
        compare(resolvidos().length,0)
    }
    function test_b03_nenhuma_candidata() {
        naAba(); abrirItem(1)
        compare([dito("tituloDasCandidatas"), achar("quadroDasCandidatas")], ["Nenhuma peça parecida no cadastro.", null])
        compare(nomeDoCursor(), "usarDadosDoXml")
        Sistema.pecas = [{id: "p9", codigo: "0900", nome: "Filtro de óleo", marca: "Tecfil", aplicacao: "", estoque: "1", preco: "10,00", unidade: "UN"}]
        clicar(achar("escolherPecaExistente"))
        tryVerify(() => w.janelinhasAbertas.length === 2, 2000, "a escolha não abriu")
        const e = w.janelinhasAbertas[1]
        tryVerify(() => e.itens && e.itens.length === 1, 2000)
        e.escolhida("p9"); e.close(); wait(50)
        compare(resolvidos().map(r => [r.dados.id, r.dados.acao, r.dados.produtoId]), [["b", "ligar", "p9"]])
        compare(recado(), "FO-108 ligado a Filtro de óleo.")
    }
    // A última: diz que acabou, e a aba fica sem número.
    function test_b04_a_ultima() {
        Sistema.pendentes = [{id: "a", item: "PAST FREIO GOL", codigo: "FR-0142", fornecedor: "Serra", nota: "9431", candidatos: pastilhas}]
        naAba(0); abrirItem(0)
        compare(avisosDe(() => keyClick(Qt.Key_Return)).map(a => a.slice(0, 2)),
                [["FR-0142 ligado a Pastilha dianteira Gol.", "info"], ["Todas as pendências foram resolvidas.", "info"]])
        verify(temTexto("Nenhuma pendência") && !!achar("vazioDasPendencias"))
        compare(nomesDasAbas(), ["Trazer cadastros", "Pendências de identificação"])
    }
    // Resolver uma muda peças: a tela de baixo se atualiza.
    function test_b05_a_tela_de_baixo_se_atualiza() {
        let vezes = 0; const conta = () => { vezes++ }
        j.importou.connect(conta)
        naAba(); abrirItem(0); mouseClick(achar("listaDeCandidatas").itemAtIndex(0), 60, 12); wait(50)
        j.importou.disconnect(conta)
        compare(vezes, 1)
    }

    // ---- Cadastrar a partir do XML (P49) ----
    function test_c01_os_campos_vem_do_xml() {
        encher(); Sistema.pendentes = Sistema.pendentes.map(p => p.id === "b" ? Object.assign({}, p, {gtin: "7891000100103"}) : p)
        naAba(0); noCadastro(1)
        compare(["nomeDaPecaNova", "codigoNoFornecedor", "unidadeDaPecaNova", "codigoDeBarrasDaPecaNova"].map(n => achar(n).texto),
                ["FILTRO OLEO", "FO-108", "UN", "7891000100103"])
        compare(dito("deOndeVemOResto"), "NCM, CEST, origem e custo vêm do XML. O preço sai da tabela da loja.")
        verify(achar("nomeDaPecaNova").entrada.activeFocus)
        compare(daAba() ? daAba().digitados : [], [], "nada foi escrito ainda")
        escrever("nomeDaPecaNova", "Filtro de oleo"); clicar(achar("salvarPecaNova")); wait(50)
        const d = resolvidos()[0].dados
        compare(Object.keys(d).sort(), ["acao", "chaveOperacao", "codigoBarras", "codigoFornecedor", "corrigir", "id", "impressao", "nome", "unidade"], "REGRA_NA_TELA")
        compare([d.acao, d.corrigir, d.nome, d.codigoFornecedor, d.unidade, d.codigoBarras], ["nova", true, "Filtro de oleo", "FO-108", "UN", "7891000100103"])
        compare([recado(), pendencias().passo], ["Filtro de oleo entrou em Peças.", "lista"])
        compare(Object.keys(pendencias().digitados), [], "o que já valeu continuou como escrito")
    }
    // O erro do núcleo aparece no campo dele, com o cursor nele, e nada do que foi escrito some.
    function test_c02_o_erro_no_campo() {
        naAba(); noCadastro(1)
        for (const [nome, valor, erro] of [["nomeDaPecaNova", "", "Informe o nome da peça."],
                                           ["codigoNoFornecedor", "JA-LIGADO", "Este código já está ligado à peça 0142."],
                                           ["unidadeDaPecaNova", "CX 2", "A unidade tem no máximo 6 letras, sem espaço (ex.: UN, KG, MT)."],
                                           ["codigoDeBarrasDaPecaNova", "ABC-12345", "Este código de barras já é da peça \"Correia dentada\"."],
                                           ["codigoDeBarrasDaPecaNova", "123", "Confira o código de barras."]]) {
            const antes = achar(nome).texto
            escrever(nome, valor); clicar(achar("salvarPecaNova")); wait(30)
            compare([achar(nome).erro, achar(nome).entrada.activeFocus, pendencias().passo], [erro, true, "cadastrar"], nome)
            compare(!!achar("ePecaQueExiste"), nome === "codigoNoFornecedor")
            escrever(nome, antes); compare(achar(nome).erro, "", "o erro ficou depois de corrigir"); esperarACalma()
        }
        compare(Sistema.pendentes.length, 4, "gravou com erro")
    }
    // Só teclado: o Enter anda pelos campos, e no último cadastra.
    function test_c03_so_teclado() {
        naAba(); tryVerify(() => nomeDoCursor().indexOf("PAST FREIO") >= 0, 1000, nomeDoCursor())
        keyClick(Qt.Key_Down); keyClick(Qt.Key_Return); tryCompare(pendencias(), "passo", "associar"); esperarACalma()
        // O Enter que abriu o passo, repetido, não cadastra. A folga fica longa: a prova não depende de a máquina estar livre.
        compare(nomeDoCursor(), "usarDadosDoXml"); pendencias().folga = 600000
        keyClick(Qt.Key_Return); tryCompare(pendencias(), "passo", "cadastrar"); wait(30)
        for (let i = 0; i < 4; i++) keyClick(Qt.Key_Return)
        compare(resolvidos().length, 0, "O_ENTER_REPETIDO_CADASTROU"); pendencias().folga = 400
        esperarACalma(); achar("nomeDaPecaNova").focarSempre()
        for (const n of ["codigoNoFornecedor", "unidadeDaPecaNova", "codigoDeBarrasDaPecaNova"]) {
            keyClick(Qt.Key_Return); verify(achar(n).entrada.activeFocus, "o Enter não foi para " + n)
        }
        keyClick(Qt.Key_Return); wait(50); compare(resolvidos().length, 1)
        // O Tab passa por todos e volta, sem sair da janelinha.
        esperarACalma(); const vistos = []
        for (let i = 0; i < 14; i++) { keyClick(Qt.Key_Tab); vistos.push(nomeDoCursor()) }
        for (const n of ["abrirAssistente", "abrirPendencia"]) verify(vistos.includes(n), "o Tab não chega a " + n + ": " + vistos.join())
    }
    // A unidade também se escolhe de uma lista.
    function test_c04_a_unidade_da_lista() {
        naAba(); noCadastro(1)
        achar("unidadeDaPecaNova").acionado(); tryVerify(() => w.janelinhasAbertas.length === 2, 2000)
        w.janelinhasAbertas[1].escolhida("JG"); w.janelinhasAbertas[1].close(); wait(50)
        compare([achar("unidadeDaPecaNova").texto, pendencias().digitados.b.campos], ["JG", {unidade: "JG"}])
    }
    // O Enter segurado anda um campo só: nunca chega a cadastrar sozinho. Solto, volta a valer.
    function test_c05_o_enter_segurado() {
        naAba(); noCadastro(1); verify(achar("nomeDaPecaNova").entrada.activeFocus)
        for (let i = 0; i < 6; i++) keyPress(Qt.Key_Return)
        wait(30); compare(resolvidos().length, 0, "O_ENTER_SEGURADO_CADASTROU")
        verify(achar("codigoNoFornecedor").entrada.activeFocus, "ATRAVESSOU_OS_CAMPOS"); keyRelease(Qt.Key_Return)
        for (let i = 0; i < 3; i++) keyClick(Qt.Key_Return)
        wait(50); compare(resolvidos().length, 1, "o Enter não voltou a valer")
        // A tecla que cadastrava foi solta já num botão ("Conferir de novo"): de volta ao campo, o primeiro Enter vale.
        noCadastro(1); achar("codigoDeBarrasDaPecaNova").focarSempre(); Sistema.cadastro = 2
        keyPress(Qt.Key_Return); tryVerify(() => achar("conferirDeNovo") && achar("conferirDeNovo").activeFocus, 1000); keyRelease(Qt.Key_Return)
        clicar(achar("conferirDeNovo")); wait(50); esperarACalma(); tryVerify(() => achar("nomeDaPecaNova").entrada.activeFocus, 1000)
        keyClick(Qt.Key_Return); verify(achar("codigoNoFornecedor").entrada.activeFocus, "O_ENTER_FICOU_PRESO")
    }
    // O código que a pessoa escreveu e não tem a quem se ligar: a tela diz. O da nota, sem fornecedor, nunca se liga.
    function test_c06_o_codigo_escrito_que_nao_se_liga() {
        for (const [ligacao, escrito, frase] of [["sem_fornecedor", "FR-9", " O código FR-9 ficou sem ligar: esta nota não tem fornecedor no cadastro."],
                                                 ["sem_fornecedor", "", ""], ["nao_ligado", "FR-9", " O código FR-9 ficou sem ligar."]]) {
            naAba(); Sistema.pendentes = Sistema.pendentes.map(p => Object.assign({}, p, {ligacao: ligacao})); noCadastro(1)
            if (escrito)
                escrever("codigoNoFornecedor", escrito)
            clicar(achar("salvarPecaNova")); wait(50)
            compare(recado(), "FILTRO OLEO entrou em Peças." + frase, "CALOU " + ligacao)
            j.close(); wait(100)
        }
    }

    // ---- Nada se perde ----
    // A seta e o Esc voltam um passo; o que foi escrito continua na pendência, cada uma com o seu.
    function test_d01_a_seta_e_o_esc() {
        naAba(); noCadastro(1); escrever("nomeDaPecaNova", "Filtro ABC")
        keyClick(Qt.Key_Escape); compare(pendencias().passo, "associar"); esperarACalma()
        keyClick(Qt.Key_Escape); compare([pendencias().passo, j.visible], ["lista", true]); esperarACalma()
        noCadastro(2); compare(achar("nomeDaPecaNova").texto, "CORREIA 6PK", "MISTUROU"); escrever("codigoDeBarrasDaPecaNova", "789")
        j.voltarUmPasso(); esperarACalma(); j.voltarUmPasso(); esperarACalma()
        noCadastro(1); compare([achar("nomeDaPecaNova").texto, achar("codigoDeBarrasDaPecaNova").texto], ["Filtro ABC", ""], "PERDEU_O_DIGITADO")
        // Quem apaga o que escreveu e volta ao que veio não tem mais nada escrito.
        escrever("nomeDaPecaNova", "FILTRO OLEO"); compare(Object.keys(pendencias().digitados), ["c"])
    }
    function test_r8_pendencia_recuperada_data() {
        return [{tag:"imediata"},{tag:"tardia",tardia:true},{tag:"falhou",tardia:true,falha:true}]
    }
    function test_r8_pendencia_recuperada(d) {
        failOnWarning(/Cannot set activeFocusOnTab|TypeError|ReferenceError/)
        Sistema.lembrancas = {"busca/ImportarCadastros":{textos:{"pendencias/pecas":"CORREIA"}}}
        // A abertura do vão pode levar mais que o intervalo entre duas tentativas de leitura.
        // Só liberar a busca depois de conferir a lista inicial, mesmo se o relógio já disparou.
        Sistema.adiarBuscaDaImportacao = !!d.tardia
        naAba()
        if (d.tardia) {
            compare(itens().length,3)
            if (d.falha)
                Sistema.recusas = {xml_pendencias_pagina:{ok:false,erro:"Confira de novo."}}
            Sistema.adiarBuscaDaImportacao = false
        }
        const busca = achar("buscaDasPendencias")
        tryCompare(busca,"texto","CORREIA",2500)
        if (d.falha) {
            tryCompare(pendencias(),"erro","Confira de novo.")
            const antes = lista()?.itemAtIndex(0)
            if (antes && antes.visible)
                mouseClick(antes,60,12)
            compare(Sistema.pedidos("xml_pendencia_abrir").length,0,"abriu o resultado antigo")
            compare(pendencias().linhas.length,0)
            clicar(achar("tentarLerDeNovo"))
        }
        tryCompare(pendencias(),"_linhasDe","CORREIA")
        compare(itens().join(),"CORREIA 6PK")
        busca.focarSempre()
        keyClick(Qt.Key_Return)
        keyClick(Qt.Key_Return)
        compare(Sistema.pedidos("xml_pendencia_abrir").length,0,"Enter escolheu sozinho")
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Return)
        compare(Sistema.pedidos("xml_pendencia_abrir").map(p=>p.dados.id),["c"])
    }
    function test_r8_busca_sem_rascunho() {
        naAba()
        escrever("buscaDasPendencias","F")
        compare(buscaGuardada(),"F","guardar a cada tecla")
        compare(guardado(),null)
        escolherAba("Trazer")
        escolherAba("Pendências")
        compare(achar("buscaDasPendencias").texto,"F")
        esperarACalma()
        keyClick(Qt.Key_Escape)
        tryVerify(()=>!j.visible)
        tryVerify(()=>Sistema.lembrancas["busca/ImportarCadastros"]===null)
        compare(guardado(),null)
    }
    function test_r8_busca_independe_de_anotar() {
        naAba()
        escrever("buscaDasPendencias","F")
        tryVerify(()=>pendencias()._linhasDe==="F")
        noCadastro(1)
        escrever("nomeDaPecaNova","Nome de teste")
        tryVerify(()=>daAba()?.digitados.length===1)
        verify(!("busca" in daAba()))
        compare(buscaGuardada(),"F")
        verificarSemSaida()
        j.perguntarAntesDeSair()
        tryVerify(()=>temTexto("Sair da importação?"))
        clicarNaPergunta("Anotar")
        tryVerify(()=>!j.visible)
        tryVerify(()=>!buscaGuardada())
        compare(daAba().digitados[0].campos.nome,"Nome de teste")
    }
    function verificarSemSaida() {
        verify(w.guardarRascunhosDaPilha())
        compare(buscaGuardada(),"F","preparar a saída preserva a busca")
    }

    // A queda conserva o passo da pendência e a busca de quem estava usando a tela.
    function test_d02_a_queda() {
        Sistema.gerente = false; Sistema.podeDescartar = false; encher()
        j.abrirCom(); digitarSenha(); escolherAba("Pendências"); wait(50)
        escrever("buscaDasPendencias", "F"); tryVerify(() => pendencias()._linhasDe === "F", 1000)
        abrirItem(0); pendencias().descartar(); descarteAberto()
        escrever("motivoDoDescarte", "Brinde"); achar("descartarPendencia")
        const senha = todos(camada(), i => i instanceof TextInput && aVista(i) && i.echoMode === TextInput.Password)[0]; senha.text = "senha-da-prova"
        keyClick(Qt.Key_Escape); tryVerify(() => w.janelinhasAbertas.length === 1, 2000); esperarACalma()
        clicar(achar("usarDadosDoXml")); wait(30); escrever("nomeDaPecaNova", "Pastilha")
        tryVerify(() => daAba() && daAba().digitados.length === 1 && daAba().digitados[0].campos.nome === "Pastilha", 2000, "NAO_GUARDOU " + JSON.stringify(daAba()))
        compare([guardado().tipo, guardado().estado.aba, daAba().passo, daAba().aberta, buscaGuardada(), daAba().digitados[0].motivo],
                ["importacao", "pendencias", "cadastrar", "a", "F", "Brinde"])
        verify(!JSON.stringify(Sistema.rascunhos).includes("senha-da-prova") && !JSON.stringify(Sistema.rascunhos).includes(j.chaveTela), "SENHA_GUARDADA")
        outraSessao()
        tryVerify(() => temTexto("Importar cadastros: autorize o acesso"), 2000, "NAO_PEDIU_A_SENHA")
        compare([Sistema.pedidos("xml_pendencias_pagina").length, Sistema.pedidos("xml_pendencia_abrir").length], [0, 0], "leu antes da senha")
        verify(!Sistema.pedidos("lembranca_ler").some(p=>p.dados.tela==="busca/ImportarCadastros"))
        digitarSenha(); tryVerify(() => pendencias() && pendencias().passo === "cadastrar", 2000, "NAO_VOLTOU_AO_PASSO")
        compare([j.aba, pendencias().aberta.id, achar("nomeDaPecaNova").texto, findChild(pendencias(), "buscaDasPendencias").texto], ["pendencias", "a", "Pastilha", "F"])
        tryVerify(() => achar("nomeDaPecaNova").entrada.activeFocus, 1000, "o cursor não voltou ao campo")
        esperarACalma(); keyClick(Qt.Key_Escape); esperarACalma(); abrirDescarte()
        compare([achar("motivoDoDescarte").texto, todos(camada(), i => i instanceof TextInput && aVista(i) && i.echoMode === TextInput.Password)[0].text], ["Brinde", ""], "o motivo não voltou, ou a senha voltou")
    }
    // Fechar o programa (ou o F11, ou trocar de usuário) antes de o instante passar: guarda na hora.
    function test_d03_fechar_o_programa() {
        naAba(); noCadastro(1); achar("nomeDaPecaNova").focarSempre(); keyClick(Qt.Key_End); keyClick("Z")
        verify(tela.temRascunhoSignificativo(), "o programa fecharia sem saber")
        verify(w.guardarRascunhosDaPilha(), "não guardou"); compare(daAba().digitados[0].campos.nome, "FILTRO OLEOZ", "PERDEU_A_ULTIMA_LETRA")
        // E a tela que é tirada de repente também guarda. Tirada na hora: se outra tela fosse montada antes, numa máquina
        // ocupada a pausa de quem escreve venceria primeiro, e a prova não valeria.
        keyClick("Y"); pilha().clear(StackView.Immediate); wait(50)
        compare(daAba().digitados[0].campos.nome, "FILTRO OLEOZY", "A_QUEDA_DA_TELA_LEVOU")
    }
    // Sair: só pergunta quem escreveu (ou escolheu arquivos). Quem só olhou, ou só procurou, sai sem pergunta e sem rascunho.
    function test_d04_a_saida() {
        naAba(); keyClick(Qt.Key_Escape); tryVerify(() => !j.visible, 2000, "PERGUNTOU_DE_NADA")
        compare(Object.keys(Sistema.rascunhos).length, 0)
        naAba(); escrever("buscaDasPendencias", "F"); compare(buscaGuardada(), "F", "a busca não foi guardada")
        esperarACalma(); keyClick(Qt.Key_Escape); tryVerify(() => !j.visible, 2000, "PERGUNTOU_DA_BUSCA")
        tryVerify(() => Object.keys(Sistema.rascunhos).length === 0, 1000, "um rascunho de só procurar")
        naAba(); noCadastro(1); escrever("nomeDaPecaNova", "Filtro"); keyClick(Qt.Key_Escape); esperarACalma(); keyClick(Qt.Key_Escape); esperarACalma()
        keyClick(Qt.Key_Escape); tryVerify(() => temTexto("Sair da importação?"), 2000, "SAIU_SEM_PERGUNTAR")
        verify(temTexto("O que você escreveu nas pendências ainda não foi gravado.") && !temTexto("arquivo"))
        clicarNaPergunta("Anotar"); tryVerify(() => !j.visible, 2000)
        compare([guardado().anotar, guardado().titulo, daAba().digitados[0].campos.nome], [true, "Pendências de identificação, na importação", "Filtro"])
        // Descartar a importação não descarta pendência nenhuma.
        outraSessao(); tryVerify(() => j.liberada && pendencias().lida, 2000); esperarACalma(); keyClick(Qt.Key_Escape)
        clicarNaPergunta("Descartar"); tryVerify(() => !j.visible, 2000); wait(50)
        compare([Object.keys(Sistema.rascunhos).length, resolvidos().length, Sistema.pendentes.length], [0, 0, 4])
    }
    function voltarALista() { keyClick(Qt.Key_Escape); esperarACalma(); keyClick(Qt.Key_Escape); esperarACalma(); compare(pendencias().passo, "lista") }
    // O que foi escrito numa que o assistente ou outro caixa já resolveu não prende a pessoa: sai, e a tela diz.
    function test_d09_o_escrito_numa_ja_resolvida() {
        naAba(); noCadastro(1); escrever("nomeDaPecaNova", "Filtro"); voltarALista()
        noCadastro(2); escrever("nomeDaPecaNova", "Correia"); voltarALista()
        // Fora da busca não é resolvida: o que foi escrito nela continua.
        escrever("buscaDasPendencias", "PAST"); tryVerify(() => itens().join() === "PAST FREIO GOL", 2000)
        pendencias().ler(); wait(30); compare(Object.keys(pendencias().digitados).sort(), ["b", "c"], "PERDEU_O_QUE_AINDA_ESPERA")
        compare(recado(), "")
        tryVerify(() => daAba() && buscaGuardada() === "PAST" && daAba().digitados.length === 2, 2000, "a prova não vale: ainda ia guardar")
        Sistema.pendentes = Sistema.pendentes.filter(p => p.id !== "b"); pendencias().ler(); wait(30)
        compare([Object.keys(pendencias().digitados), recado()],
                [["c"], "\"FILTRO OLEO\" já tinha sido resolvido. O que você escreveu nele não foi gravado."], "FICOU_PRESO")
        tryVerify(() => daAba() && daAba().digitados.map(d => d.id).join() === "c", 2000, "o rascunho não soube")
        Sistema.pendentes = Sistema.pendentes.filter(p => p.id !== "c"); pendencias().ler(); wait(30)
        compare([Object.keys(pendencias().digitados), recado()],
                [[], "\"FILTRO OLEO\" já tinha sido resolvido. O que você escreveu nele não foi gravado.\n\"CORREIA 6PK\" já tinha sido resolvido. O que você escreveu nele não foi gravado."])
        keyClick(Qt.Key_Escape); tryVerify(() => !j.visible, 2000, "PERGUNTOU_DO_QUE_NAO_EXISTE")
        tryVerify(() => Object.keys(Sistema.rascunhos).length === 0, 1000, "O_RASCUNHO_FICOU")
    }
    // De volta do rascunho direto numa pendência, a notícia da outra espera a pessoa chegar à lista.
    function test_d10_a_noticia_espera_a_lista() {
        naAba(); noCadastro(2); escrever("nomeDaPecaNova", "Correia"); voltarALista(); noCadastro(1); escrever("nomeDaPecaNova", "Filtro")
        tryVerify(() => daAba() && daAba().digitados.length === 2 && daAba().aberta === "b", 2000)
        Sistema.pendentes = Sistema.pendentes.filter(p => p.id !== "c")
        outraSessao(); tryVerify(() => pendencias() && pendencias().passo === "cadastrar", 2000); esperarACalma()
        // O escrito na que já foi resolvida espera a pessoa chegar à lista, onde a tela diz isso.
        compare([achar("nomeDaPecaNova").texto, Object.keys(pendencias().digitados).sort()], ["Filtro", ["b", "c"]], "LARGOU_SEM_DIZER")
        clicar(achar("salvarPecaNova")); wait(50); compare(pendencias().passo, "lista")
        compare(recado(), "Filtro entrou em Peças.\n\"CORREIA 6PK\" já tinha sido resolvido. O que você escreveu nele não foi gravado.", "CALOU")
        // O que se perdeu fica até a pessoa ler; o que deu certo passa sozinho.
        compare(noAbismo().map(a => a.tipo), ["info", "acao"])
    }
    // A que foi para o gerente pode voltar: o que foi escrito nela fica guardado, a tela diz uma vez só, e volta com ela.
    function test_d12_o_escrito_numa_do_gerente_fica() {
        const doGerente = (id, sim) => Sistema.pendentes = Sistema.pendentes.map(p => p.id !== id ? p : Object.assign({}, p, {destino: sim ? "gerente" : undefined}))
        const fica = item => "\"" + item + "\" agora espera uma escolha, em Diferenças entre caixas. O que você escreveu nele fica guardado, caso ele volte para cá."
        naAba(); noCadastro(2); escrever("nomeDaPecaNova", "Correia"); voltarALista()
        tryVerify(() => daAba() && daAba().digitados.length === 1, 2000, "a prova não vale: ainda ia guardar")
        // Pela leitura da lista.
        doGerente("c", true); pendencias().ler(); wait(30)
        compare([Object.keys(pendencias().digitados), recado(), itens()],
                [["c"], fica("CORREIA 6PK"), ["PAST FREIO GOL", "FILTRO OLEO"]], "APAGOU_O_DO_GERENTE")
        pendencias().ler(); wait(30); compare([recado(), noAbismo()[0].vezes], [fica("CORREIA 6PK"), 0], "REPETIU")
        // Ao abrir.
        calar()
        noCadastro(1); escrever("nomeDaPecaNova", "Filtro"); voltarALista(); doGerente("b", true)
        esperarACalma(); mouseClick(lista().itemAtIndex(1), 60, 12); wait(80)
        compare([pendencias().passo, Object.keys(pendencias().digitados).sort(), recado()],
                ["lista", ["b", "c"], fica("FILTRO OLEO")], "APAGOU_AO_ABRIR")
        tryVerify(() => daAba() && daAba().digitados.map(d => d.id).join() === "b,c", 2000, "SAIU_DO_RASCUNHO")
        // De volta para a pessoa, o que ela escreveu volta com ela.
        doGerente("c", false); pendencias().ler(); wait(30); noCadastro(itens().indexOf("CORREIA 6PK"))
        compare(achar("nomeDaPecaNova").texto, "Correia", "PERDEU_O_ESCRITO")
        // E se for de novo para o gerente, a tela diz de novo.
        voltarALista(); calar(); pendencias().ler(); wait(30)
        compare(recado(), "", "a prova não vale: o recado ficou")
        doGerente("c", true); pendencias().ler(); wait(30)
        compare([Object.keys(pendencias().digitados).sort(), recado()], [["b", "c"], fica("CORREIA 6PK")], "CALOU_NA_SEGUNDA")
    }
    // O "Continuar" dos Rascunhos com a outra aba aberta: o escrito numa já resolvida espera a pessoa ver a lista, onde a tela diz.
    function test_d13_a_noticia_nao_fica_escondida() {
        naAba(); noCadastro(1); escrever("nomeDaPecaNova", "Filtro"); voltarALista(); j.irParaAba("cadastros")
        tryVerify(() => daAba() && guardado().estado.aba === "cadastros" && daAba().digitados.length === 1, 2000, "a prova não vale: ainda ia guardar")
        Sistema.pendentes = Sistema.pendentes.filter(p => p.id !== "b")
        outraSessao(); tryVerify(() => j.liberada && pendenciasLidas(), 2000); wait(700)
        const aba = findChild(j.contentItem, "pendenciasDaImportacao")
        compare([j.aba, Object.keys(aba.digitados), daAba().digitados.map(d => d.id)], ["cadastros", ["b"], ["b"]], "APAGOU_ESCONDIDO")
        escolherAba("Pendências"); wait(30)
        compare([Object.keys(pendencias().digitados), recado()],
                [[], "\"FILTRO OLEO\" já tinha sido resolvido. O que você escreveu nele não foi gravado."], "CALOU")
    }
    // Com uma pendência aberta, a leitura de "Conferir de novo" também não larga o escrito de outra: a notícia espera a lista.
    function test_d14_a_noticia_espera_sair_do_passo() {
        naAba(); noCadastro(1); escrever("nomeDaPecaNova", "Filtro"); voltarALista(); noCadastro(2)
        Sistema.pendentes = Sistema.pendentes.filter(p => p.id !== "b"); pendencias().mudaram = true; pendencias().conferirDeNovo(); wait(60)
        compare([pendencias().passo, Object.keys(pendencias().digitados)], ["cadastrar", ["b"]], "LARGOU_NO_PASSO")
        voltarALista(); pendencias().ler(); wait(30)
        compare([Object.keys(pendencias().digitados), recado()],
                [[], "\"FILTRO OLEO\" já tinha sido resolvido. O que você escreveu nele não foi gravado."], "CALOU")
    }
    // Escrito enquanto o Rustinho lê os arquivos, ainda não está guardado: a tela sabe, não sai dali, e guarda quando ele acaba.
    function test_d11_escrever_durante_a_leitura() {
        naAba(); noCadastro(1); escolher(); compare(j.trabalho, "lendo"); tryVerify(() => guardado() !== null, 2000)
        j.irParaAba("pendencias"); wait(30); compare(pendencias().passo, "cadastrar"); escrever("nomeDaPecaNova", "Filtro")
        tryVerify(() => j.rascunhoFalhou, 2000, "ACHOU_QUE_GUARDOU"); compare(daAba().digitados, [], "a prova não vale: já estava guardado")
        voltarALista(); clicar(achar("abrirAssistente")); wait(100)
        verify(j.visible && String(pilha().currentItem).indexOf("TelaPendenciasXml") < 0, "SAIU_SEM_GUARDAR")
        acabar(); tryVerify(() => daAba().digitados.length === 1 && daAba().digitados[0].campos.nome === "Filtro", 2000, "PERDEU_O_ESCRITO")
        tryCompare(j, "rascunhoFalhou", false, 1000)
    }
    // Cadastrar os arquivos com algo escrito nas pendências: os arquivos acabam, e o que foi escrito continua guardado.
    function test_d05_cadastrar_com_algo_escrito() {
        naAba(); noCadastro(1); escrever("nomeDaPecaNova", "Filtro"); j.voltarUmPasso(); esperarACalma(); j.voltarUmPasso(); esperarACalma()
        j.irParaAba("cadastros"); escolher(); acabar(); tryCompare(j, "passo", 3); const chave = j.chave
        clicar(achar("cadastrarImportacao")); wait(30); acabar(); tryCompare(j, "aba", "pendencias", 1000)
        compare([j.arquivos, guardado().estado.arquivos, daAba().digitados[0].campos.nome], [[], [], "Filtro"], "PERDEU_O_ESCRITO")
        verify(j.chave !== chave, "a próxima importação levaria a mesma chave")
        compare(itens().slice(0, 3), ["ITEM NOVO 0", "ITEM NOVO 1", "PAST FREIO GOL"])
        compare(lista().currentIndex, 0, "a lista não voltou ao começo")
    }
    // A leitura dos arquivos continua enquanto a pessoa olha as pendências, e não toma o cursor dela.
    function test_d06_ler_e_olhar_as_pendencias() {
        encher(); abrir(); escolher(); escolherAba("Pendências"); wait(80)
        compare([j.aba, j.passo, j.trabalho], ["pendencias", 2, "lendo"])
        // O núcleo está ocupado: o clique espera a vez dele, a tela diz por quê, e "Aguarde" não aparece.
        esperarACalma(); mouseClick(lista().itemAtIndex(1), 60, 12); wait(80)
        compare([pendencias().passo, dito("esperandoAVez")], ["lista", "O Rustinho está lendo os arquivos e já abre."])
        verify(!temTexto("Aguarde"))
        // Outro clique enquanto o primeiro espera não abre outra.
        mouseClick(lista().itemAtIndex(0), 60, 12)
        acabar(); tryCompare(pendencias(), "passo", "associar", 1000); wait(150)
        compare(pendencias().aberta.id, "b", "ABRIU_DUAS")
        compare([j.aba, j.passo], ["pendencias", 3], "a leitura tirou a pessoa das pendências")
        tryVerify(() => nomeDoCursor() === "usarDadosDoXml", 1000, nomeDoCursor())
        // O que vem das notas é dito; e a volta mostra a prévia pronta.
        esperarACalma(); keyClick(Qt.Key_Escape); esperarACalma()
        verify(dito("motivosDasPendencias").startsWith("2 itens destas notas precisam de identificação. Eles chegam aqui depois de cadastrar."), dito("motivosDasPendencias"))
        verify(dito("motivosDasPendencias").indexOf("Mais de uma peça parecida: 2") >= 0)
        keyClick(Qt.Key_Escape); compare([j.aba, j.passo, j.visible], ["cadastros", 3, true])
        tryVerify(() => nomeDoCursor() === "Clientes", 1000, nomeDoCursor())
    }
    // Quem está escrevendo na busca continua nela quando a leitura acaba.
    function test_d08_a_leitura_nao_toma_o_cursor() {
        encher(); abrir(); escolher(); escolherAba("Pendências"); wait(50)
        const b = achar("buscaDasPendencias"); b.focarSempre(); keyClick("F")
        acabar(); tryCompare(j, "passo", 3, 1000); wait(80)
        verify(b.entrada.activeFocus, "A_LEITURA_TOMOU_O_CURSOR"); keyClick("I"); tryVerify(() => itens().join() === "FILTRO OLEO", 1000, itens().join())
    }
    // De volta de um rascunho direto nas pendências, com arquivos escolhidos: eles são conferidos quando a pessoa for a eles.
    function test_d07_os_arquivos_esperam() {
        encher(); abrir(); escolher(); acabar(); tryCompare(j, "passo", 3); j.irParaAba("pendencias"); wait(50)
        outraSessao(); tryVerify(() => pendencias() && pendencias().lida, 2000)
        compare([j.aba, j.arquivos, Sistema.pedidos("importar_previa").length], ["pendencias", tres, 0])
        escolherAba("Trazer"); lendo(); acabar(); tryCompare(j, "passo", 3, 1000)
    }

    // ---- Descartar (P50) ----
    function descarteAberto() { tryVerify(() => w.janelinhasAbertas.length === 2 && w.janelinhasAbertas[1].opened, 5000, "o descarte não abriu") }
    function abrirDescarte() { clicar(achar("descartarItem")); descarteAberto() }
    function campoDaSenha() { return todos(camada(), i => i instanceof TextInput && aVista(i) && i.echoMode === TextInput.Password)[0] || null }
    function test_e01_descartar_pede_o_motivo_e_a_senha() {
        Sistema.podeDescartar = false
        naAba(); abrirItem(0); abrirDescarte()
        compare(dito("qualPendencia"), "NF 9431  ·  Item FR-0142")
        verify(achar("motivoDoDescarte").entrada.activeFocus && campoDaSenha())
        // Sem motivo: é ele que falta, e a senha nem é olhada.
        campoDaSenha().text = "senha-da-prova"; clicar(achar("confirmarDescarte")); wait(50)
        compare([achar("motivoDoDescarte").erro, Sistema.pedidos("gerente_liberar").length], ["Diga por que descartar esta pendência.", 0], "GASTOU_A_SENHA")
        // Senha errada: nada é descartado.
        escrever("motivoDoDescarte", "Brinde"); compare(achar("motivoDoDescarte").erro, "")
        campoDaSenha().text = "errada"; clicar(achar("confirmarDescarte")); tryVerify(() => temTexto("Senha errada."), 2000)
        compare([Sistema.pendentes.length, campoDaSenha().text], [4, ""], "DESCARTOU_SEM_A_SENHA")
        campoDaSenha().text = "senha-da-prova"; clicar(achar("confirmarDescarte")); tryVerify(() => w.janelinhasAbertas.length === 1, 2000, "não descartou")
        // A senha liberou exatamente este descarte, e uma vez.
        const l = Sistema.pedidos("gerente_liberar").pop().dados, r = resolvidos().pop().dados
        compare([l.comando, JSON.stringify(l.dados)], ["xml_pendencia_resolver", JSON.stringify(r)])
        compare([r.id, r.acao, r.motivo, Sistema.autorizado], ["a", "descartar", "Brinde", ""])
        compare([pendencias().passo, itens(), recado()], ["lista", ["FILTRO OLEO", "CORREIA 6PK"], "Pendência descartada. O item continua na nota de compra."])
        // A outra pede a senha de novo.
        abrirItem(0); abrirDescarte(); compare([campoDaSenha().text, achar("motivoDoDescarte").texto], ["", ""])
        escrever("motivoDoDescarte", "Outro"); clicar(achar("confirmarDescarte")); wait(100)
        compare(Sistema.pendentes.length, 3, "A_SENHA_VALEU_DE_NOVO")
        verify(!JSON.stringify(Sistema.rascunhos).includes("senha-da-prova"))
    }
    function test_e02_o_gerente_que_esta_usando_nao_digita_senha() {
        naAba(); abrirItem(0); abrirDescarte()
        compare([campoDaSenha(), achar("notaDaSenha")], [null, null], "PEDIU_A_SENHA_AO_GERENTE")
        clicar(achar("confirmarDescarte")); compare(achar("motivoDoDescarte").erro, "Diga por que descartar esta pendência.")
        escrever("motivoDoDescarte", "Brinde"); keyClick(Qt.Key_Return); tryVerify(() => w.janelinhasAbertas.length === 1, 2000)
        compare([Sistema.pedidos("gerente_liberar").length, Sistema.pendentes.length], [0, 3])
    }
    // 023: o "Abrir Compras" do aviso leva a Compras, e a janelinha não fica na frente. O que ela escreveu espera nos Rascunhos.
    function test_e04_abrir_compras_pelo_aviso() {
        naAba(); abrirItem(1); abrirDescarte(); escrever("motivoDoDescarte", "Brin")
        keyClick(Qt.Key_Escape); tryVerify(() => w.janelinhasAbertas.length === 1, 2000); esperarACalma()
        pendencias().voltarUmPasso(); esperarACalma()
        abrirItem(0); abrirDescarte(); escrever("motivoDoDescarte", "Brinde"); keyClick(Qt.Key_Return)
        tryVerify(() => w.janelinhasAbertas.length === 1, 2000)
        const f = w.avisosDoAbismo, botao = () => f.vivas().find(c => f.dizer(c).botao === "Abrir Compras")
        tryVerify(() => botao() !== undefined, 2000)
        verify(j.temTrabalho, "a prova não tem o que guardar")
        // Com o descarte de outra pendência aberto (uma pergunta), ninguém sai do lugar.
        abrirItem(0); abrirDescarte()
        f.agir(botao(), false); wait(50)
        compare([w.janelinhasAbertas.length, String(pilha().currentItem).includes("TelaCompras"), botao() !== undefined], [2, false, true], "PASSOU_POR_CIMA_DA_PERGUNTA")
        keyClick(Qt.Key_Escape); tryVerify(() => w.janelinhasAbertas.length === 1, 2000); esperarACalma()
        f.agir(botao(), false)
        tryVerify(() => String(pilha().currentItem).includes("TelaCompras"), 3000)
        tryVerify(() => !j.visible, 2000, "ABRIU_ATRAS_DA_JANELINHA")
        compare(botao(), undefined)
        verify(JSON.stringify(Sistema.rascunhos).includes("Brin"), "PERDEU_O_QUE_ELA_ESCREVEU")
        tryVerify(() => noAbismo().some(a => a.texto === "A importação continua guardada nos Rascunhos."), 1000)
    }
    // Desistir do descarte guarda o motivo; a lista que se atualiza por baixo não fecha a janelinha nem troca a pendência.
    function test_e03_a_linha_pode_sumir_por_baixo() {
        naAba(); abrirItem(0); abrirDescarte(); escrever("motivoDoDescarte", "Brin")
        Sistema.pendentes = [{id: "z", item: "CHEGOU AGORA", codigo: "Z-1", fornecedor: "Auto Sul", nota: "9999"}].concat(Sistema.pendentes)
        // Com o descarte por cima, no mesmo vão, a importação não aparece: a lista dela se renova assim mesmo.
        findChild(j.contentItem, "pendenciasDaImportacao").ler(); wait(100)
        compare([w.janelinhasAbertas.length, dito("qualPendencia"), achar("motivoDoDescarte").texto], [2, "NF 9431  ·  Item FR-0142", "Brin"])
        verify(achar("motivoDoDescarte").entrada.activeFocus, "a lista tomou o cursor da janelinha")
        keyClick(Qt.Key_Escape); tryVerify(() => w.janelinhasAbertas.length === 1, 2000); esperarACalma()
        abrirDescarte(); compare(achar("motivoDoDescarte").texto, "Brin", "PERDEU_O_MOTIVO")
        escrever("motivoDoDescarte", "Brinde"); clicar(achar("confirmarDescarte")); tryVerify(() => w.janelinhasAbertas.length === 1, 2000)
        compare(resolvidos().pop().dados.id, "a")
        compare(Sistema.pendentes.map(p => p.id), ["z", "b", "g", "c"])
    }

    // ---- Os cadastros mudaram (04 §3.5) ----
    function test_f01_trabalho_parado() {
        naAba(); abrirItem(0)
        Sistema.cadastro = 2
        mouseClick(achar("listaDeCandidatas").itemAtIndex(0), 60, 12); wait(80)
        compare([Sistema.pendentes.length, pendencias().passo], [4, "associar"], "GRAVOU_O_QUE_MUDOU")
        compare(dito("fraseDosCadastros"), "Os cadastros mudaram desde a conferência.")
        verify(achar("conferirDeNovo").activeFocus, "o cursor não foi para o caminho")
        // Dispensar a pílula não tira a frase; trocar de aba também não.
        compare(recado(), "Os cadastros mudaram desde a conferência."); calar(); compare(recado(), "")
        j.irParaAba("cadastros"); wait(30); j.irParaAba("pendencias"); wait(30)
        compare(dito("fraseDosCadastros"), "Os cadastros mudaram desde a conferência.", "A_FRASE_SUMIU")
        const antes = Sistema.pedidos("xml_pendencia_abrir").length
        esperarACalma(); clicar(achar("conferirDeNovo")); wait(50)
        compare([achar("fraseDosCadastros"), pendencias().passo, pendencias().aberta.impressao, Sistema.pedidos("xml_pendencia_abrir").length], [null, "associar", "a-2", antes + 1])
        esperarACalma(); mouseClick(achar("listaDeCandidatas").itemAtIndex(0), 60, 12); wait(50)
        compare(Sistema.pendentes.map(p => p.id), ["b", "g", "c"])
    }
    // O aviso leva a mesma frase, o mesmo botão e o mesmo assunto do assistente: um só na tela, e parado.
    function test_f02_o_mesmo_aviso_do_assistente() {
        naAba(); abrirItem(0)
        const ditos = avisosDe(() => pendencias().mudaramOsCadastros())
        compare(ditos.length, 1)
        compare([ditos[0][0], ditos[0][1], ditos[0][2].botao, ditos[0][2].assunto, ditos[0][2].parado],
                ["Os cadastros mudaram desde a conferência.", "acao", "Conferir de novo", "cadastros_mudaram", true])
        // Apertado no aviso, confere; apertado outra vez, tarde, não faz nada.
        wait(20); esperarACalma(); ditos[0][2].acao(); wait(50); compare(achar("fraseDosCadastros"), null)
        const lidas = () => Sistema.chamados.filter(c => c.cmd.startsWith("xml_")).length, n = lidas()
        ditos[0][2].acao(); wait(50); compare(lidas(), n)
    }
    // Conferido pela frase da aba, o aviso sai junto: ele não fica dizendo que os cadastros mudaram, com um botão que não faz
    // nada. Se mudarem de novo, ele volta.
    function test_f04_o_aviso_sai_com_a_conferencia() {
        naAba(); abrirItem(0)
        for (const volta of [1, 2]) {
            pendencias().mudaramOsCadastros(); wait(30)
            compare(noAbismo().map(a => [a.texto, a.botao]), [["Os cadastros mudaram desde a conferência.", "Conferir de novo"]], "volta " + volta)
            esperarACalma(); clicar(achar("conferirDeNovo")); wait(50)
            compare(recado(), "", "O_AVISO_FICOU " + volta)
        }
        // Chegando itens de uma importação, a leitura é nova: também sai.
        pendencias().mudaramOsCadastros(); wait(30); pendencias().receber(""); wait(30); compare(recado(), "", "O_AVISO_FICOU na importação")
        // E a tela que fecha o leva.
        pendencias().mudaramOsCadastros(); wait(30); abrirTela("TelaPecas"); wait(300)
        verify(!noAbismo().some(a => a.texto.startsWith("Os cadastros mudaram")), "O_AVISO_FICOU sem a tela")
    }
    // Com a aba fora da vista, o botão do aviso confere e diz que conferiu: a pessoa não fica sem resposta. E a janelinha que
    // fecha leva o aviso junto: o botão dele não teria mais o que conferir.
    function test_f05_conferir_com_a_aba_fora_da_vista_data() {
        return [{tag: "na outra aba"}, {tag: "na outra aba, sem dar certo", falha: true}, {tag: "na navegação guiada", guia: true}, {tag: "fechada", fechada: true}]
    }
    function test_f05_conferir_com_a_aba_fora_da_vista(d) {
        naAba(); pendencias().mudaramOsCadastros(); wait(30)
        if (d.guia || d.fechada) { j.naGuia = !!d.guia; j.close(); tryVerify(() => !j.visible, 2000); wait(50) }
        else j.irParaAba("cadastros")
        wait(30)
        if (d.fechada) {
            compare(noAbismo().map(a => a.texto), [], "O_BOTAO_MORTO_FICOU")
            return
        }
        compare(noAbismo().map(a => a.botao), ["Conferir de novo"], "a prova não vale: o aviso saiu")
        const lidas = Sistema.pedidos("xml_pendencias_pagina").length
        if (d.falha) Sistema.recusas = {xml_pendencias_pagina: {ok: false, erro: "Prova", campo: null}}
        w.avisosDoAbismo.agir(w.avisosDoAbismo.vivas()[0], false); wait(50)
        compare(Sistema.pedidos("xml_pendencias_pagina").length, lidas + 1)
        compare(noAbismo().map(a => [a.texto, a.tipo]),
                [d.falha ? ["Não deu para conferir os cadastros agora. Abra as Pendências de identificação e tente de novo.", "erro"]
                         : ["Cadastros conferidos. Abra as Pendências de identificação para continuar.", "ok"]], "CALOU")
        // Com a aba à vista, ela mesma é a resposta.
        if (d.guia) j.close()
        Sistema.recusas = {}; naAba(); pendencias().mudaramOsCadastros(); wait(30); w.avisosDoAbismo.agir(w.avisosDoAbismo.vivas()[0], false); wait(50); compare(recado(), "")
    }
    // Descartando, a mesma coisa: nada é gravado, e o motivo fica.
    function test_f03_mudaram_no_cadastrar() {
        naAba(); noCadastro(1); escrever("nomeDaPecaNova", "Filtro"); Sistema.cadastro = 2
        clicar(achar("salvarPecaNova")); wait(80)
        compare([dito("fraseDosCadastros"), achar("nomeDaPecaNova").texto, Sistema.pendentes.length], ["Os cadastros mudaram desde a conferência.", "Filtro", 4])
        clicar(achar("conferirDeNovo")); wait(50)
        compare([pendencias().passo, achar("nomeDaPecaNova").texto], ["cadastrar", "Filtro"], "CONFERIR_LEVOU_O_ESCRITO")
        esperarACalma(); clicar(achar("salvarPecaNova")); wait(50); compare(Sistema.pendentes.length, 3)
    }

    // ---- Outro caixa resolveu no meio ----
    function test_g01_outro_caixa_resolveu() {
        // Ao abrir.
        naAba(); Sistema.pendentes = Sistema.pendentes.filter(p => p.id !== "b")
        esperarACalma(); mouseClick(lista().itemAtIndex(1), 60, 12); wait(80)
        compare([pendencias().passo, recado(), itens()], ["lista", "\"FILTRO OLEO\" já tinha sido resolvido.", ["PAST FREIO GOL", "CORREIA 6PK"]])
        // No meio, com algo escrito.
        calar(); noCadastro(1); escrever("nomeDaPecaNova", "Correia"); Sistema.pendentes = Sistema.pendentes.filter(p => p.id !== "c")
        clicar(achar("salvarPecaNova")); wait(80)
        compare([pendencias().passo, recado(), Object.keys(pendencias().digitados)],
                ["lista", "\"CORREIA 6PK\" já tinha sido resolvido. O que você escreveu nele não foi gravado.", []])
        // Ela virou do gerente.
        calar(); Sistema.pendentes = Sistema.pendentes.map(p => p.id === "a" ? Object.assign({}, p, {destino: "gerente"}) : p)
        esperarACalma(); mouseClick(lista().itemAtIndex(0), 60, 12); wait(80)
        compare([pendencias().passo, recado()], ["lista", "\"PAST FREIO GOL\" agora espera uma escolha, em Diferenças entre caixas."])
        verify(!temTexto("Esta pendência já foi resolvida"), "o erro do núcleo apareceu")
    }
    function test_g02_no_meio_do_descarte() {
        naAba(); abrirItem(0); abrirDescarte(); escrever("motivoDoDescarte", "Brinde")
        Sistema.pendentes = Sistema.pendentes.filter(p => p.id !== "a")
        clicar(achar("confirmarDescarte")); tryVerify(() => w.janelinhasAbertas.length === 1, 2000, "a janelinha ficou aberta sobre nada")
        compare([pendencias().passo, itens().length], ["lista", 2])
        verify(recado().startsWith("\"PAST FREIO GOL\" já tinha sido resolvido."), recado())
    }
    // Qualquer outra recusa: dita, sem perder nada; a mesma decisão de novo leva a mesma chave.
    function test_g03_a_mesma_decisao_a_mesma_chave() {
        naAba(); noCadastro(1); escrever("nomeDaPecaNova", "Filtro")
        Sistema.recusas = {xml_pendencia_resolver: {ok: false, erro: "Não foi possível gravar agora. Nada foi mudado.", campo: null}}
        clicar(achar("salvarPecaNova")); wait(50)
        compare([dito("erroDasPendencias"), achar("nomeDaPecaNova").texto], ["Não foi possível gravar agora. Nada foi mudado.", "Filtro"])
        clicar(achar("salvarPecaNova")); wait(50)
        const c = resolvidos().map(r => r.dados.chaveOperacao); compare([c.length, c[0]], [2, c[1]], "CHAVE_NOVA")
        compare(Sistema.pendentes.length, 3)
        // Desfeita no assistente, ela volta igual: a mesma decisão vale de novo, e não é tomada pela de antes.
        encher(); pendencias().ler(); wait(30); noCadastro(1); escrever("nomeDaPecaNova", "Filtro"); clicar(achar("salvarPecaNova")); wait(50)
        verify(resolvidos().pop().dados.chaveOperacao !== c[0], "A_DESFEITA_NAO_GRAVA_DE_NOVO"); compare(Sistema.pendentes.length, 3)
        // Outra decisão, outra chave.
        abrirItem(0); mouseClick(achar("listaDeCandidatas").itemAtIndex(0), 60, 12); wait(50)
        compare(new Set(resolvidos().map(r => r.dados.chaveOperacao)).size, 3)
    }

    // ---- O assistente, o cursor e o leitor de tela ----
    // Lá, o que a importação tem continua nos Rascunhos.
    function test_h01_abrir_o_assistente() {
        naAba(); noCadastro(1); escrever("nomeDaPecaNova", "Filtro"); keyClick(Qt.Key_Escape); esperarACalma(); keyClick(Qt.Key_Escape); esperarACalma()
        clicar(achar("abrirAssistente")); tryVerify(() => String(pilha().currentItem).indexOf("TelaPendenciasXml") >= 0, 3000, "não foi ao assistente")
        compare(daAba().digitados[0].campos.nome, "Filtro", "PERDEU_O_ESCRITO")
        compare(w.janelinhasAbertas.length, 0)
    }
    // A outra janelinha por cima devolve o cursor ao que a pessoa estava fazendo, e não à lista.
    function test_h02_o_cursor_depois_de_uma_janelinha() {
        const porCima = () => {
            w.confirmar("Prova", "Uma pergunta por cima", "Certo", () => {}, "principal")
            tryVerify(() => w.janelinhasAbertas.length === 2, 2000); wait(50)
            keyClick(Qt.Key_Escape); tryVerify(() => w.janelinhasAbertas.length === 1, 2000); wait(80)
        }
        naAba(); keyClick(Qt.Key_Down); porCima(); verify(nomeDoCursor().indexOf("FILTRO OLEO") >= 0, "o cursor não voltou à linha: " + nomeDoCursor())
        achar("buscaDasPendencias").focarSempre(); porCima(); verify(achar("buscaDasPendencias").entrada.activeFocus, "A_LISTA_TOMOU_O_CURSOR")
        noCadastro(1); achar("codigoNoFornecedor").focarSempre(); porCima(); verify(achar("codigoNoFornecedor").entrada.activeFocus, "A_LISTA_TOMOU_O_CURSOR")
    }
    function test_h03_leitor_de_tela() {
        naAba()
        compare([achar("buscaDasPendencias").entrada.Accessible.name, lista().Accessible.name], ["Buscar por peça, código ou fornecedor", "Itens que precisam de identificação"])
        const semNome = () => todos(camada(), i => aVista(i) && i.enabled && i.activeFocusOnTab && i.Accessible && i.Accessible.role !== Accessible.NoRole
                                              && !i.Accessible.name && !i.text && !(i instanceof TextInput)).map(i => i.objectName || String(i))
        compare(semNome(), [])
        abrirItem(0); compare([achar("listaDeCandidatas").Accessible.name, semNome()], ["Peças candidatas no cadastro", []])
        const n = findChild(achar("listaDeCandidatas").itemAtIndex(0), "alvoDaLinha").Accessible.name
        for (const parte of ["Associar", "0142", "Pastilha dianteira Gol", "Fras-le"]) verify(n.indexOf(parte) >= 0, n)
        clicar(achar("usarDadosDoXml")); wait(50)
        compare([achar("nomeDaPecaNova").entrada.Accessible.name, semNome()], ["Nome da peça", []])
    }
    // As janelinhas de dentro só são montadas quando alguém as chama.
    function test_h04_so_monta_quando_alguem_chama() {
        naAba(); abrirItem(0)
        const montadas = () => todos(camada(), i => i.sourceComponent !== undefined && i.item && i.active && String(i.item).match(/Descartar|EscolherPeca|EscolherUnidade/)).length
        compare(montadas(), 0, "MONTOU_SEM_PRECISAR"); abrirDescarte(); compare(w.janelinhasAbertas.length, 2)
    }

    // ---- O desenho ----
    function test_i01_cabe_em_todos_os_tamanhos_data() {
        const l = []
        for (const [a, b] of [[1280, 760], [1366, 768], [1920, 1080], [1024, 600], [400, 800], [340, 480]])
            for (const m of ["dely", "dely_noite", "cerejeira", "cerejeira_noite"])
                l.push({tag: a + "x" + b + " " + m, l: a, a: b, tema: m})
        return l
    }
    // Nada cortado, nada sobreposto, nada fora da janelinha; e os botões à vista em todos os passos.
    function conferirODesenho(onde, botoes) {
        wait(60)
        parar()
        // As pílulas ficam embaixo dela, no mesmo vão: nem elas a cobrem, nem ela as corta.
        const v = w.telaPartida, c = j.contentItem, borda = c.mapToItem(null, 0, 0), fim = v.corteAgora + v.folhaAgora
        verify(v.vao - v.folhaAgora >= v.altura - 0.5, onde + " CORTOU_O_AVISO: " + (v.vao - v.folhaAgora) + " de " + v.altura)
        for (const t of todos(c, i => aVista(i) && typeof i.text === "string" && i.text !== "" && i.font !== undefined && i.width > 0)) {
            if (t.truncated !== undefined) verify(!t.truncated, onde + " CORTADO: " + t.text)
            const p = t.mapToItem(null, 0, 0)
            verify(p.x >= borda.x - 1 && p.x + t.width <= borda.x + c.width + 1, onde + " SAIU_DO_LADO: " + t.text)
        }
        for (const nome of botoes) {
            const b = achar(nome); verify(b, onde + " sem " + nome)
            const p = b.mapToItem(null, 0, 0)
            verify(p.y >= 0 && p.y + b.height <= fim + 0.5, onde + " FORA_DA_VISTA: " + nome)
            verify(p.y + b.height <= borda.y + c.height + 1, onde + " fora da janelinha: " + nome)
        }
        const rets = botoes.map(n => { const b = achar(n), p = b.mapToItem(null, 0, 0); return [n, p.x, p.y, p.x + b.width, p.y + b.height] })
        for (let a = 0; a < rets.length; a++) for (let b = a + 1; b < rets.length; b++)
            verify(rets[a][3] <= rets[b][1] + 1 || rets[b][3] <= rets[a][1] + 1 || rets[a][4] <= rets[b][2] + 1 || rets[b][4] <= rets[a][2] + 1,
                   onde + " SOBREPOS: " + rets[a][0] + " e " + rets[b][0])
    }
    function test_i01_cabe_em_todos_os_tamanhos(d) {
        Tema.tema = d.tema; w.width = d.l; w.height = d.a; tryVerify(() => Tema.largura === d.l && Tema.altura === d.a, 2000); wait(60)
        naAba(20)
        Sistema.podeDescartar = false
        conferirODesenho("lista", ["buscaDasPendencias", "quadroDasPendencias", "abrirAssistente", "abrirPendencia"])
        verify(lista().height >= Tema.medida.linhaDupla, "a lista ficou sem lugar: " + lista().height)
        // Com um aviso no abismo, a janelinha tem menos altura, e tudo continua cabendo.
        w.avisar("O valor não confere.", "erro"); passar(400)
        conferirODesenho("lista com um aviso", ["buscaDasPendencias", "quadroDasPendencias", "abrirAssistente", "abrirPendencia"])
        calar(); passar(400)
        // Na janela pequena, quantas esperam o gerente é dito depois da última linha.
        if (d.l === 340) {
            compare(achar("comOGerente"), null)
            lista().positionViewAtEnd(); passar(60); lista().positionViewAtEnd(); passar(60)
            const g = achar("comOGerenteNaLista"), y = g.mapToItem(lista(), 0, 0).y
            compare(g.text, "1 espera uma escolha, em Diferenças entre caixas."); verify(y >= -1 && y + g.height <= lista().height + 1, "CORTADA " + y)
            lista().positionViewAtBeginning()
        }
        pendencias().mudaramOsCadastros(); passar(400)
        // Na janela pequena, só o que falta fazer; conferido, a lista volta inteira.
        conferirODesenho("lista com a frase", d.l === 340 ? ["conferirDeNovo", "abrirAssistente"] : ["conferirDeNovo", "quadroDasPendencias", "abrirAssistente", "abrirPendencia"])
        compare(!!achar("quadroDasPendencias"), d.l !== 340)
        clicar(achar("conferirDeNovo")); passar(400)
        conferirODesenho("lista conferida", ["buscaDasPendencias", "quadroDasPendencias", "abrirAssistente", "abrirPendencia"])
        abrirItem(0); conferirODesenho("associar", ["descartarItem", "escolherPecaExistente", "usarDadosDoXml"])
        // As candidatas alcançam a vista, rolando.
        const c = achar("listaDeCandidatas"); c.irParaLinha(1); wait(50)
        abrirDescarte()
        const p = achar("confirmarDescarte"), y = p.mapToItem(null, 0, 0).y; verify(y > 0 && y + p.height <= w.height, "descartar fora da vista")
        keyClick(Qt.Key_Escape); tryVerify(() => w.janelinhasAbertas.length === 1, 2000); esperarACalma()
        clicar(achar("usarDadosDoXml")); wait(30); conferirODesenho("cadastrar", ["salvarPecaNova"])
        // O último campo aparece quando o cursor chega nele.
        achar("codigoDeBarrasDaPecaNova").focarSempre(); wait(80)
        const b = achar("codigoDeBarrasDaPecaNova"), m = achar("rolagemDaPendencia"), yb = b.mapToItem(m, 0, 0).y
        verify(yb > -b.height && yb < m.height, "o campo com o cursor ficou fora da vista: " + yb)
        Tema.tema = "dely"
    }
    // Sem o abismo (a reserva), o recado é lido aqui dentro: na janela pequena ele aparece inteiro, em cima da lista.
    function test_i02_o_recado_na_janela_pequena() {
        w.abismoLigado = false; w.width = 340; w.height = 480; wait(60)
        naPrevia(); achar("cadastrarImportacao").click(); wait(30); acabar(); tryCompare(j, "aba", "pendencias", 1000); wait(150)
        const r = achar("recadoDasPendencias"), l = lista(); verify(r, "o recado sumiu")
        const y = r.mapToItem(l, 0, 0).y; verify(y >= 0, "RECADO_CORTADO " + y)
        verify(achar("buscaDasPendencias").entrada.activeFocus)
        keyClick(Qt.Key_Down); tryVerify(() => linhaAVista(l), 2000, "a seta andou para fora da vista")
    }
    // O recado de uma decisão também: resolvida a primeira, ou uma do meio da lista, o que foi feito está à vista.
    function test_i04_o_recado_da_decisao() {
        w.abismoLigado = false; w.width = 340; w.height = 480; wait(60)
        for (const i of [0, 7]) {
            naAba(20); const l = lista(); l.irParaLinha(i); tryVerify(() => linhaAVista(l), 2000); esperarACalma()
            pendencias().abrir(pendencias().linhas[i]); tryCompare(pendencias(), "passo", "associar"); esperarACalma()
            pendencias().associar(pastilhas[0]); wait(150)
            const r = achar("recadoDasPendencias"); verify(r, "o recado sumiu")
            const y = r.mapToItem(l, 0, 0).y; verify(y >= 0 && y < l.height, "RECADO_CORTADO " + i + ": " + y)
            compare(l.currentIndex, 0, "o botão abriria uma que não está à vista")
            keyClick(Qt.Key_Down); tryVerify(() => linhaAVista(l), 2000, "a seta andou para fora da vista")
            j.close(); wait(100)
        }
    }
    // Com o abismo, quem diz é ele, e a lista fica onde a pessoa estava.
    function test_i07_com_o_abismo_a_lista_nao_volta_ao_comeco() {
        w.width = 340; w.height = 480; wait(60)
        naAba(20); const l = lista(); l.irParaLinha(7); tryVerify(() => linhaAVista(l), 2000); esperarACalma()
        pendencias().abrir(pendencias().linhas[7]); tryCompare(pendencias(), "passo", "associar"); esperarACalma()
        pendencias().associar(pastilhas[0]); wait(150)
        verify(recado().indexOf(" é Pastilha dianteira Gol.") > 0 || recado().indexOf(" ligado a Pastilha dianteira Gol.") > 0, recado())
        // Aberto o vão, a janelinha encolhe, e a lista traz de volta a linha em que a pessoa estava.
        tryVerify(() => w.telaPartida.aberto && !w.telaPartida.movendo, 3000); wait(200)
        verify(l.currentIndex >= 6 && linhaAVista(l), "A_LISTA_PULOU " + l.currentIndex)
    }
    // A notícia do que não foi gravado, com a pessoa no meio da lista: também à vista.
    function test_i06_a_noticia_na_janela_pequena() {
        w.abismoLigado = false; w.width = 340; w.height = 480; wait(60)
        naAba(20); noCadastro(0); escrever("nomeDaPecaNova", "Pastilha"); voltarALista()
        const l = lista(); l.irParaLinha(9); tryVerify(() => linhaAVista(l), 2000); wait(400)
        Sistema.pendentes = Sistema.pendentes.filter(p => p.id !== "a"); pendencias().ler(); wait(150)
        const r = achar("recadoDasPendencias"); verify(r, "CALOU")
        const y = r.mapToItem(l, 0, 0).y; verify(y >= 0 && y < l.height, "RECADO_CORTADO " + y)
    }
    // O motivo de um campo recusado aparece inteiro, e não só o campo em vermelho.
    function test_i05_o_motivo_do_erro_a_vista() {
        w.width = 340; w.height = 480; wait(60)
        naAba(); noCadastro(1)
        for (const [nome, valor] of [["unidadeDaPecaNova", "CX 2"], ["codigoDeBarrasDaPecaNova", "ABC-12345"]]) {
            const antes = achar(nome).texto; escrever(nome, valor); clicar(achar("salvarPecaNova")); wait(150)
            const c = achar(nome), m = achar("rolagemDaPendencia"), y = c.mapToItem(m, 0, 0).y; verify(c.erro !== "")
            verify(y >= -1 && y + c.height <= m.height + 1, "O_MOTIVO_FICOU_FORA " + nome + ": " + y + " + " + c.height + " em " + m.height)
            escrever(nome, antes); esperarACalma()
        }
    }
    // O que as notas vão trazer chega com a lista já à vista: também aparece desde o começo, e quem andou na lista não pula.
    function test_i03_o_recado_que_chega_depois() {
        w.width = 340; w.height = 480; wait(60)
        for (const andou of [false, true]) {
            encher(20); abrir(); escolher(); j.irParaAba("pendencias"); wait(100)
            const l = lista(); l.positionViewAtBeginning()
            if (andou) { l.irParaLinha(9); tryVerify(() => linhaAVista(l), 2000, "a prova não vale: a lista não andou"); wait(100) }
            acabar(); tryCompare(j, "passo", 3); wait(150)
            const m = achar("motivosDasPendencias")
            if (andou) verify(l.currentIndex === 9 && linhaAVista(l), "A_LISTA_PULOU")
            else verify(m && m.mapToItem(l, 0, 0).y >= 0, "RECADO_CORTADO " + (m ? m.mapToItem(l, 0, 0).y : ""))
            j.close(); wait(100)
        }
    }

    // ---- As sobras da T118 ----
    // 9a: quem fecha durante a conferência larga a prévia: o Rustinho não continua lendo para ninguém.
    function test_j01_fechar_larga_a_previa() {
        naPrevia(); trocar("qCompras"); compare(j.trabalho, "conferindo"); verify(Sistema.emCurso); const antes = Sistema.largadas
        j.close(); tryVerify(() => !j.visible, 2000)
        compare(Sistema.largadas, antes + 1, "CONTINUA_LENDO_PARA_NINGUEM")
        acabar(); wait(100)
    }
    // 9a: continuar um rascunho não aproveita a senha que sobrou da navegação guiada.
    function test_j02_continuar_pede_a_senha_de_novo() {
        encher(); Sistema.gerente = false
        j.abrirCom(); digitarSenha(); escolher(); acabar(); tryCompare(j, "passo", 3)
        const chave = j.chaveTela, id = Object.keys(Sistema.rascunhos)[0]
        // A guia fecha a janelinha sem encerrar nada.
        j.naGuia = true; j.close(); tryVerify(() => !j.visible, 2000); verify(j.liberada, "a prova não vale: a senha já tinha acabado")
        j.continuar({resumo: {id: id}, estado: Sistema.rascunhos[id].estado})
        tryVerify(() => temTexto("Importar cadastros: autorize o acesso"), 2000, "NAO_PEDIU_A_SENHA")
        compare([Sistema.pedidos("gerente_encerrar").pop().dados.chave, achar("listaDaPrevia")], [chave, null])
        digitarSenha(); lendo(); acabar(); tryCompare(j, "passo", 3)
    }
    // 9b: outros arquivos durante a leitura largam a leitura de antes, e a deles começa logo.
    function test_j03_outros_arquivos_durante_a_leitura() {
        abrir(); escolher(); Sistema.paraLogo = true
        j.ler(["file:///loja/outro.xml"])
        tryVerify(() => Sistema.emCurso && Sistema.emCurso.dados.arquivos.join() === "/loja/outro.xml", 2000, "ESPEROU_A_DE_ANTES")
        compare(Sistema.largadas, 1)
        compare([j.passo, dito("erroDaImportacao")], [2, ""]); acabar(); tryCompare(j, "passo", 3)
        compare(j.arquivos, ["/loja/outro.xml"])
    }
    // 9c: a conferência traz os números de agora, também os das pendências e das categorias: nenhuma linha fica escondida.
    function test_j04_a_conferencia_renova_tudo() {
        Sistema.notas = Object.assign({}, Sistema.notas, {pecasLojaNovas: 0, gtinLoja: 0, identificarLoja: 0})
        naPrevia(); compare(linha("qPecasLoja"), null, "a prova não vale: a loja já trazia alguma coisa")
        // Outro caixa mudou o cadastro: agora as notas da loja trazem itens para identificar.
        Sistema.versao = 2; Sistema.notas = Object.assign({}, Sistema.notas, {identificarForn: 5, identificarLoja: 4, comprasNaoServe: 3})
        trocar("qCompras"); acabar(); wait(50)
        verify(linha("qPecasLoja"), "A_LINHA_FICOU_ESCONDIDA")
        verify(todos(linha("qPecasLoja"), i => i.text === "Itens para identificar depois de cadastrar." && aVista(i)).length === 1, "a linha não diz por que está ali")
        verify(textos().some(t => t.startsWith("9 itens precisam de identificação")), "O_NUMERO_E_O_DE_ANTES")
        verify(textos().some(t => t.startsWith("3 notas não servem para Compras")), "O_NUMERO_E_O_DE_ANTES")
        j.irParaAba("pendencias"); wait(50); verify(dito("motivosDasPendencias").indexOf("Mais de uma peça parecida: 9") >= 0, dito("motivosDasPendencias"))
    }
    // 9d (a sonda z05): o mesmo código de barras novo nas duas origens. Com as duas de fora e a prévia refeita inteira, a linha
    // marcada como de fora continua no quadro, para poder voltar.
    function test_j05_a_linha_de_fora_nao_some() {
        Sistema.notas = Object.assign({}, Sistema.notas, {pecasLojaNovas: 1, pecasFornecedorNovas: 0, identificarForn: 0, gtinForn: 0, comprasNovas: 0, comprasNaoServe: 0,
                                                          gtinNasDuas: 1})
        naPrevia(); compare([!!linha("qPecasLoja"), !!linha("qPecasFornecedor")], [true, false], "pela loja, a do fornecedor não muda nada")
        trocar("qPecasLoja"); acabar(); wait(50); verify(linha("qPecasFornecedor"), "sem a loja, quem traz é o fornecedor")
        trocar("qPecasFornecedor"); acabar(); wait(50)
        verify(selo("qPecasLoja") && selo("qPecasFornecedor"))
        // Os arquivos lidos outra vez: a escolha continua, e a linha também.
        j.ler(tres.map(a => "file://" + a)); lendo(); acabar(); wait(50)
        if (Sistema.emCurso) acabar(); wait(50)
        verify(linha("qPecasFornecedor") && selo("qPecasFornecedor"), "SUMIU_DE_FORA")
        trocar("qPecasFornecedor"); if (Sistema.emCurso) acabar(); wait(50)
        verify(linha("qPecasFornecedor") && !selo("qPecasFornecedor"), "não deu para voltar")
    }
}
"""


if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    raise SystemExit(importar.rodar(raiz, sys.argv[2:], cena=CENA))
