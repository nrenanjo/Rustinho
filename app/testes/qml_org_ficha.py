#!/usr/bin/env python3
"""Ficha, serviços e etiquetas no Main real. RUSTINHO_FOTOS aponta para as capturas."""
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

AQUI = Path(__file__).resolve().parent
sys.path.insert(0, str(AQUI))
import qml_janelinha_no_vao as vao

CENA = vao.CENA.split("    function test_01_")[0].replace('name: "JanelinhaNoVao"', 'name: "Organizacao"') + r"""
    function preparar() {
        naLoja()
        Tema.oculto = false
        const p = Object.assign({}, fichaDaPeca, {
            tipo: "produto", nome: "Pastilha dianteira Scania", marca: "Fras-le", codigo: "0142", unidade: "JG",
            local: "A-03", categoria: "Freios", codigoBarras: "", codigoOriginal: "PD/60", custo: "80,00",
            estoque: "18", estoqueValor: 18000, estoqueMinimo: "4", descontoMaximo: "10", comissao: "2", peso: "0,9",
            criadoPor:"Ana", criadoEm:"2026-03-02T13:12:00Z", atualizadoPor:"João", atualizadoEm:"2026-12-11T17:20:00Z",
            historico: [{quando:"2026-12-11T17:20:00Z", usuario:"João", descricao:"Cadastro alterado", detalhes:["Local: A-03", "Custo: 80,00"]}],
            movimentos: [{quando:"2026-12-12T12:32:00Z", usuario:"Ana", descricao:"Venda 1842", quantidade:"-1", saldo:"18"},
                         {quando:"2026-12-11T13:00:00Z", usuario:"João", descricao:"Compra", quantidade:"10", saldo:"19"}],
            precos: ["Revenda","Oficina","Atacado","Balcão","Especial"].map((nome,i) => ({
                nome:nome, tabela:i+1, preco:[120,112,100,108,96][i]+",00", lucro:String([50,40,25,35,20][i]), lucroSugeridoServico:"35"})),
            fornecedores:[{fornecedorId:"f1", fornecedor:"Serra Distribuidora", codigo:"FR-0142", fator:"1"},
                          {fornecedorId:"f2", fornecedor:"Auto Sul", codigo:"P-60", fator:"12"}],
            aplicacoes: ["R 440","P 310"].map(modelo => ({montadora:"Scania", modelo:modelo, motor:"13 L", anoInicio:"2013", anoFim:"2016", observacao:""})),
            equivalentes:[{marca:"Cobreq",codigo:"N-123"},{marca:"TRW",codigo:"RC-0142"}], observacoes:"Conferir o modelo da pinça."
        })
        Api.respostas.numero_somar = d => ok({texto: String(Number(d.somar[0]) - Number(d.subtrair[0]))})
        Api.respostas.produto_abrir = ok(p)
        Api.respostas.produto_novo = ok(Object.assign({}, p, {id:"", nome:"", marca:"", codigo:"", codigoPrevisto:"01801", codigoOriginal:"",
            aplicacoes:[], equivalentes:[], historico:[], fornecedores:[], criadoEm:"", atualizadoEm:"", estoqueInicial:"0", ncm:""}))
        Api.respostas.produto_sugestoes.dados.descontoPeca = "10"
        Api.respostas.produto_sugestoes.dados.descontoServico = "5"
    }
    function cenarios() {
        const modos = ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]
        return modos.map(m => ({tag:m, tema:m, l:1366, a:768})).concat([[1920,1080],[1024,600],[400,800]].map(
            z => ({tag:z.join("x"), tema:"dely", l:z[0], a:z[1]})))
    }
    function botao(texto) {
        const b = botaoCom(tela, texto)
        verify(!!b, "Falta o atalho " + texto)
        return b
    }
    function tabAte(item) {
        for (let i = 0; !item.activeFocus && i < 80; ++i) keyClick(Qt.Key_Tab)
        verify(item.activeFocus, "Tab não chegou a " + (item.text || item.objectName))
    }
    function teclar(texto) {
        const b = botao(texto)
        tabAte(b)
        keyClick(Qt.Key_Return)
        assentar(tela, 90)
    }
    function cartaoDaFicha(id) {
        const c = lista(id)
        verify(c && c.visible, "Cartão fora da vista: " + id)
        return lugar(c)
    }
    function retratar(nome, d) {
        assentar(tela, 70)
        foto(nome + "_" + d.tema + "_" + d.l + "x" + d.a)
        const cartoes = todos(tela, i => i.visible && i.rotuloDoTitulo !== undefined)
        for (const c of cartoes) {
            const l = lugar(c)
            verify(l.x >= 0 && l.x + l.w <= w.width + 1, nome + " passou da janela " + c.objectName)
            for (const campo of todos(c, i => i.visible && i.entrada && i.rotulo !== undefined)) {
                const r = lugar(campo)
                verify(r.x >= l.x - 1 && r.x + r.w <= l.x + l.w + 1 && r.pe <= l.pe + 1,
                       nome + " " + campo.rotulo + " fora de " + c.objectName + JSON.stringify([l,r]))
            }
            for (const outro of cartoes) {
                if (outro === c) continue
                const r = lugar(outro)
                verify(r.x >= l.x+l.w || l.x >= r.x+r.w || l.pe <= r.y || r.pe <= l.y, nome + " sobreposição " + c.objectName + "/" + outro.objectName)
            }
        }
    }
    function noPainel(j, rotulo) {
        const c = todos(j.contentItem, i => i.rotulo === rotulo && i.visible && i.entrada)[0]
        verify(!!c, "Faltou " + rotulo)
        return c
    }
    function test_paineis_data() { return cenarios() }
    function test_paineis(d) {
        preparar()
        tamanho(d.l, d.a)
        Tema.tema = d.tema
        ir("TelaPeca", {produtoId:"p1"})
        quieta()
        botao("Unidades").click()
        const un = abriuNoVao()
        retratar("unidade", d)
        const sigla = noPainel(un, "Sigla")
        sigla.texto = "XQ"
        compare(tela.coletarRetrato().janelinha.sigla, "XQ")
        sigla.texto = ""
        keyClick(Qt.Key_Escape)
        fecharam()
        botao("Tamanho ou cor").click()
        const grade = abriuNoVao()
        retratar("tamanho", d)
        verify(noPainel(grade, "Este produto é").entrada.activeFocus)
        keyClick(Qt.Key_Escape)
        fecharam()
        botao("Ajustar").click()
        const aj = abriuNoVao()
        verify(!aj.podeAjustar)
        const qtd = noPainel(aj, "Quantidade contada agora")
        qtd.texto = "18"
        verify(!aj.podeAjustar)
        aj.recontagem = true
        verify(aj.podeAjustar, "Duas contagens podem ser confirmadas com o mesmo saldo")
        aj.recontagem = false
        qtd.texto = "-1"
        verify(!aj.podeAjustar)
        qtd.texto = "17"
        compare(aj.diferenca, "-1")
        verify(aj.podeAjustar)
        botaoCom(aj.contentItem, "Contagem").click()
        retratar("ajuste", d)
        verify(tela.guardarRascunhoAgora())
        const r = tela.coletarRetrato()
        compare([r.janelinha.quantidade,r.janelinha.motivo], ["17","Contagem"])
        aj.close()
        fecharam()
        tela.reporJanela(r.janelinha)
        abriuNoVao()
        compare(tela.coletarRetrato().janelinha,r.janelinha)
        qtd.texto = ""
        noPainel(aj,"Motivo").texto = ""
        keyClick(Qt.Key_Escape)
        fecharam()
    }
    function test_retomar_e_guiar() {
        preparar()
        ir("TelaPeca", {produtoId:"p1"})
        quieta()
        const anterior = tela.coletarRetrato()
        delete anterior.vista
        delete anterior.posicoes
        anterior.mostrarOutros = true
        // O rascunho de antes das vistas volta à ficha, onde está quase tudo o que se digita, e não à parte dos preços.
        tela.mudarVista("principal")
        tela.restaurarRetrato(anterior)
        wait(50)
        compare(tela.vista, "principal")
        lista("campoNcm").texto = "123"
        const falta = tela.pendenciasDeValidacao().find(p => p.chave === "ncm")
        verify(!!falta)
        falta.preparar()
        tryVerify(() => falta.item.visible)
        compare(tela.vista, "fiscal")
        compare(falta.item.texto,"123")
        const salvo = tela.coletarRetrato()
        tela.mudarVista("principal")
        tela.restaurarRetrato(salvo)
        tryCompare(tela, "vista", "fiscal")
        compare(lista("campoNcm").texto,"123")
    }
    function test_teclado() {
        preparar()
        tamanho(1366, 768)
        ir("TelaPeca", {produtoId:"p1"})
        quieta()
        tabAte(lista("campoUnidade").entrada)
        keyClick(Qt.Key_Down)
        abriuNoVao()
        keyClick(Qt.Key_Escape)
        fecharam()
        const preco = tela.linhasDePreco()[0].campoPreco
        teclar("Outros preços")
        compare(tela.vista, "precos")
        tabAte(preco.entrada)
        preco.entrada.selectAll()
        keyClick("9")
        compare(tela.coletar().precos[0].digitado, "preco")
        keyClick(Qt.Key_Escape)
        tryCompare(tela,"vista","principal")
        verify(preco.visible && !tela.acompanha)
        teclar("Aplicações e equivalências")
        teclar("Adicionar carro")
        verify(todos(tela, i => i.dica === "Montadora" && i.entrada && i.entrada.activeFocus).length > 0)
        keyClick("V")
        compare(tela.coletar().aplicacoes[2].montadora.toUpperCase(),"V")
        teclar("Adicionar equivalente")
        compare(tela.coletar().equivalentes.length, 3)
        keyClick(Qt.Key_Escape)
        tryCompare(tela,"vista","principal")
        const cod = todos(tela, i => i.entrada && i.texto === "FR-0142" && i.visible)[0]
        tabAte(cod.entrada)
        keyClick("X")
        verify(tela.coletar().codigosFornecedor[0].codigo.includes("X"))
        teclar("Histórico")
        compare(tela.movimentos[0].saldo,"18")
        compare(tela.coletarRetrato().vista,"estoque")
        keyClick(Qt.Key_Escape)
        tryCompare(tela,"vista","principal")
        teclar("Conferir")
        verify(lista("campoNcm").visible)
        keyClick(Qt.Key_Escape)
        tryCompare(tela,"vista","principal")
        keyClick(Qt.Key_F2)
        tryVerify(() => Api.chamados.some(c => c.cmd === "produto_salvar"))
    }
    function test_t121_sem_auditar_taxa_vazia() {
        preparar()
        Api.respostas.produto_abrir.dados.comissao = ""
        let exibicoes = 0
        Api.respostas.olho_privacidade = p => {
            if ((p.grupos || []).includes("comissao")) ++exibicoes
            return ok({protegidos:[], liberados:p.grupos || [], autorizado:false})
        }
        ir("TelaPeca", {produtoId:"p1"})
        quieta()
        tela.mudarVista("precos")
        quieta()
        const c = campoCom("Comissão do vendedor")
        compare(c.texto, "")
        verify(!c.entrada.readOnly)
        compare(exibicoes, 0, "T121_TAXA_VAZIA")
        c.focar()
        keyClick(Qt.Key_0)
        tryCompare(c,"texto","0")
        tryVerify(() => exibicoes > 0)
        verify(!c.privadoCoberto)
    }
    function test_t121_comissao_da_ficha_e_da_variacao() {
        preparar()
        Api.respostas.olho_privacidade = p => ok({protegidos: ["comissao"],
            liberados: (p.grupos || []).filter(g => g !== "comissao"), autorizado: false})
        ir("TelaPeca", {produtoId:"p1"})
        quieta()
        tela.mudarVista("precos")
        quieta()
        function conferir(c) {
            verify(!!c)
            compare(c.texto, "2")
            verify(c.privadoCoberto && c.entrada.readOnly, "T121_TAXA_COBERTA")
            verify(!c.mostrarCopiar && !c.mostrarColar)
            verify(!c.entrada.displayText.includes("2"))
            verify(w.contextoOlho.grupos.includes("comissao"))
            Tema.gruposLiberados = w.contextoOlho.grupos
            Tema.protegidos = false
            tryVerify(() => !c.privadoCoberto && !c.entrada.readOnly)
            compare(c.entrada.displayText, "2")
            Tema.cobrirProtegidos()
            tryVerify(() => c.privadoCoberto && c.entrada.readOnly)
            compare(c.texto, "2")
        }
        conferir(campoCom("Comissão do vendedor"))
        tela.abrirVariacao({atual:"M",nova:"G",conferindo:true,comissao:"2",origem:"2"})
        tryVerify(() => ServicosDaTela.janelinhasAbertas.length > 0)
        const j = Array.from(ServicosDaTela.janelinhasAbertas).pop()
        conferir(findChild(j.contentItem,"comissaoVariacao"))
    }
    function test_ficha_data() { return cenarios() }
    function test_ficha(d) {
        preparar()
        tamanho(d.l, d.a)
        Tema.tema = d.tema
        ir("TelaPeca")
        quieta()
        compare(w.activeFocusItem, campoCom("Nome da peça").entrada)
        const a = cartaoDaFicha("cartaoPeca"), b = cartaoDaFicha("resumoPrecos"), e = cartaoDaFicha("cartaoEstoque"), f = cartaoDaFicha("resumoFiscal")
        verify(d.l < 760 ? b.y > a.pe : b.x > a.x+a.w && a.y === b.y)
        verify(b.pe < e.y && e.pe < f.y && b.x === e.x && e.x === f.x)
        botao("Tamanho ou cor")
        botao("Aplicações e equivalências")
        retratar("nova", d)
        botao("Conferir").click()
        assentar(tela, 60)
        verify(lista("campoNcm").visible)
        for (const bloco of ["icms","pis","ipi","combustivel"]) {
            tela.blocoFiscal = bloco
            retratar(bloco, d)
        }
        ir("TelaPeca", {novoServico:true})
        quieta()
        verify(campoCom("Nome do serviço") && !lista("cartaoEstoque").visible && campoCom("Comissão do vendedor"))
        retratar("servico", d)
        ir("TelaPeca", {produtoId:"p1"})
        quieta()
        retratar("peca", d)
        for (const [texto,nome] of [["Outros preços","precos"],["Aplicações e equivalências","aplicacoes"],["Histórico","estoque"]]) {
            botao(texto).click()
            assentar(tela, 90)
            compare(tela.vista, nome)
            retratar(nome, d)
            keyClick(Qt.Key_Escape)
            tryCompare(tela, "vista", "principal")
        }
    }
    function prepararEtiquetas() {
        naLoja()
        const modelos = [
            {id:"65",nome:"65 por folha",colunas:5,linhas:13,largura:38.1,altura:21.2,topo:10.7,esquerda:4.7,espacoH:2.5,espacoV:0,detalhe:"38 × 21 mm"},
            {id:"33",nome:"33 por folha",colunas:3,linhas:11,largura:63.5,altura:25.4,topo:8.8,esquerda:7.2,espacoH:2.5,espacoV:0,detalhe:"64 × 25 mm"},
            {id:"21",nome:"21 por folha",colunas:3,linhas:7,largura:63.5,altura:38.1,topo:15.15,esquerda:7.2,espacoH:2.5,espacoV:0,detalhe:"64 × 38 mm"}]
        Api.respostas.etiquetas_opcoes = ok({modelo:"33",modelos:modelos,loja:true,barras:true,ajusteX:0,ajusteY:0})
        Api.respostas.etiqueta_previa = d => {
            const n = Number(d.id)
            return ok({produtoId:d.id, codigo:["0142","0108","0087"][n],nome:["Pastilha dianteira Scania","Filtro de óleo","Óleo sintético 5W30"][n],
                barras:"1011000110101000110110010100110011101000010100110010111010110111000110101011011000110101",
                textoBarras:"789000111222"+n, preco:["120,00","28,00","46,00"][n], oferta:null, bloqueio:"",semPreco:false})
        }
        Api.respostas.produto_por_codigo = d => ok({id:"0"})
        Api.respostas.lembranca_ler = p => Api.lerLembranca(p, w.estado, null)
        Api.respostas.lembranca_guardar = p => Api.guardarLembranca(p, w.estado)
    }
    function test_etiquetas_data() { return cenarios() }
    function test_etiquetas(d) {
        prepararEtiquetas()
        tamanho(d.l, d.a)
        Tema.tema = d.tema
        ir("TelaEtiquetas")
        quieta()
        const abas = lista("abasEtiquetas")
        verify(abas && abas.visible, "Abas Peças e Folha e ajuste")
        verify(!lista("imprimirEtiquetas").enabled)
        digitar("0142")
        keyClick(Qt.Key_Return)
        tryCompare(tela,"total",1)
        tela.adicionar("1",2)
        tela.adicionar("2",3)
        tryCompare(tela,"total",6)
        quieta()
        verify(!partida.aberto, "Aviso inesperado ao montar a fila")
        retratar("etiquetas", d)
        const l = lugar(lista("listaDeEtiquetas")), p = cartaoDaFicha("naEtiqueta")
        verify(d.l < 760 ? p.y > l.pe : p.x >= l.x + l.w, "Prévia fora da coluna")
        const qtd = findChild(lista("listaDeEtiquetas").itemAtIndex(1),"campoQuantidadeEtiqueta")
        qtd.texto = "2.50"
        qtd.editado()
        verify(!lista("imprimirEtiquetas").enabled)
        compare(tela.retratoDaLista().itens[1].edicao, "2.50")
        qtd.texto = "2"
        qtd.editado()
        botao("Folha e ajuste").click()
        tryCompare(tela,"parte","folha")
        assentar(tela,100)
        const folha = lista("papelA4")
        tryVerify(() => folha.activeFocus)
        keyClick(Qt.Key_Down)
        compare(tela.inicio,1)
        keyClick(Qt.Key_Space)
        compare(tela.inicio,4)
        retratar("folha", d)
        const a = cartaoDaFicha("folhaEtiquetas"), b = cartaoDaFicha("formatoFolha"), c = cartaoDaFicha("ajusteFino")
        verify(b.pe < c.y && b.x === c.x && (d.l < 760 ? b.y > a.pe : b.x > a.x+a.w))
        const livre = todos(folha,i => i.objectName === "celulaEtiqueta" && i.index === 5)[0]
        verify(livre.visible && livre.enabled && livre.width > 0 && livre.height > 0)
        tryVerify(() => !ServicosDaTela.descartandoCliqueNaLista && !ServicosDaTela.conferindoLinhaDoToque, 2000)
        mouseMove(livre, livre.width/2, livre.height/2)
        mouseClick(livre, livre.width/2, livre.height/2)
        tryCompare(tela, "inicio", 6, 1000, "Célula em " + visto(livre) + ", cursor em " + folha.cursor)
        for (const m of ["65","21","33"]) {
            tela.mudarModelo(m)
            assentar(tela, 60)
            compare(tela.inicio,1)
            const celulas = todos(folha,i => i.objectName === "celulaEtiqueta")
            compare(celulas.length,Number(m))
            for (const cel of celulas)
                verify(cel.x >= 0 && cel.y >= 0 && cel.x+cel.width <= folha.width+1 && cel.y+cel.height <= folha.height+1)
        }
        verify(tela.guardarRascunhoAgora())
        const ult = Api.chamados.filter(c => c.cmd === "trabalho_guardar").pop()
        compare(ult.dados.estado.parte,"folha")
        compare(ult.dados.estado.itens.length,3)
        tela.parte = "pecas"
        verify(tela.retomar(ult.dados.estado))
        compare(tela.parte, "folha")
        compare(tela.total, 6)
        compare(tela.pedidoImpressao().itens.map(i => i.quantidade), [1,2,3])
        tela.parte = "pecas"
        tela.bloqueadas = Array.from({length:8}, (_,i) => ({quantidade:1,
            etiqueta:{produtoId:"p"+i,nome:"Peça "+i,bloqueio:"Código repetido"}}))
        assentar(tela, 100)
        const pendentes = lista("pendenciasDasEtiquetas")
        verify(pendentes.contentHeight > pendentes.height)
        pendentes.contentY = pendentes.contentHeight - pendentes.height
        const tirar = todos(pendentes, i => i.text === "Tirar" && i.clicked).pop()
        const y = tirar.mapToItem(pendentes, 0, 0).y
        verify(y >= 0 && y + tirar.height <= pendentes.height + 1)
        compare(tela.pedidoImpressao().itens.length, 3)
    }
    function test_reabrir_folha() {
        prepararEtiquetas()
        const estado = {parte:"folha", modelo:"33", inicio:4, ajusteX:"-1,5",
            itens:[{produtoId:"1", quantidade:2, edicao:"2.50"}]}
        ir("TelaEtiquetas", {rascunhoRecuperado:{estado:estado, resumo:{id:"r1"}}})
        quieta()
        compare(tela.parte, "folha")
        compare(tela.inicio, 4)
        compare(tela.pedidoImpressao().ajusteX, -15)
        verify(!lista("imprimirEtiquetas").enabled)
        const folha = lista("papelA4")
        const celula = todos(folha,i => i.objectName === "celulaEtiqueta" && i.index === 5)[0]
        tryVerify(() => !ServicosDaTela.descartandoCliqueNaLista && !ServicosDaTela.conferindoLinhaDoToque)
        mouseMove(celula, celula.width/2, celula.height/2)
        mouseClick(celula, celula.width/2, celula.height/2)
        tryCompare(tela,"inicio",6)
        tela.parte = "pecas"
        tryVerify(() => lista("listaDeEtiquetas").itemAtIndex(0) !== null)
        compare(findChild(lista("listaDeEtiquetas").itemAtIndex(0),"campoQuantidadeEtiqueta").texto,"2.50")
    }
    function test_teclado_etiquetas() {
        prepararEtiquetas()
        ir("TelaEtiquetas")
        quieta()
        for (let i=0; i<2; i++) {
            digitar("0142")
            keyClick(Qt.Key_Return)
        }
        compare(tela.total,2)
        teclar("Folha e ajuste")
        tryVerify(() => lista("papelA4").activeFocus)
        keyClick(Qt.Key_Right)
        keyClick(Qt.Key_Return)
        compare(tela.inicio,2)
        tabAte(lista("modeloFolha").combo)
        keyClick(Qt.Key_Return)
        abriuNoVao()
        keyClick(Qt.Key_Escape)
        fecharam()
        tabAte(campoCom("Para a direita").entrada)
        keyClick("1")
        compare(tela.pedidoImpressao().ajusteX,10)
        keyClick(Qt.Key_F2)
        tryVerify(() => Api.chamados.some(c=> c.cmd === "impressaoSimulada" && c.dados.inicio === 2 && c.dados.itens[0].quantidade === 2))
    }
}
"""

def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else AQUI.parents[1]
    fotos = os.environ.get("RUSTINHO_FOTOS", "")
    if fotos:
        Path(fotos).mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix="rustinho-ficha-") as pasta:
        os.environ["QML_IMPORT_PATH"] = vao.partida_real.compilar(raiz, pasta)
        sistema = vao.SISTEMA.replace("QtObject {", "QtObject {\n    function conferir_campo(tipo, valor) { return !!valor }", 1)
        api = vao.API.replace("    function gravar(cmd, dados)", """    function imprimir(tipo, dados, depois) {
        chamados.push({cmd:"impressaoSimulada", dados:JSON.parse(dados)})
        depois(null)
    }
    function gravar(cmd, dados)""", 1)
        return vao.bancada.rodar(raiz, CENA.replace("FOTOS", json.dumps(fotos)), api=api,
            extras=dict(vao.partida_real.TIPOS, Sistema=sistema),
            casos=[c if "::" in c else "Organizacao::" + c for c in sys.argv[2:]])


if __name__ == "__main__":
    sys.exit(main())
