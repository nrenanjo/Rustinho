#!/usr/bin/env python3
"""023. As faixas fixas de Peças, de Compras e do CNPJ em conflito deram lugar ao abismo, com o Main e a tela partida de verdade.

- o que acabou de acontecer (o resumo da importação, a nota descartada) sai no abismo e não ocupa lugar na tela;
- o trabalho parado (itens de XML, arquivos esperando, notas de outro CNPJ, conferência da nota) continua dito dentro da
  tela, numa frase com o botão de sempre, até resolver: nem o clique nem reabrir a tela o tiram;
- os arquivos que não entraram: um erro curto no abismo e a lista inteira, com cada motivo, numa janelinha;
- abrir ou reabrir a tela não cria aviso: quem lembra do trabalho parado, a cada 45 minutos, é o Início;
- o mesmo assunto não empilha;
- o modo seguro mora no abismo, em qualquer tela, enquanto durar: não se dispensa, leva ao backup, e a tela começa no alto;
- a lista e a comparação de cada aviso são só conteúdo: servem em qualquer largura e superfície, sem janelinha em volta;
- nada cortado nem sobreposto na janela estreita e baixa, e o mesmo desenho nos quatro temas.

Com RUSTINHO_FOTOS=<pasta>, grava as telas como a pessoa as vê.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_023_faixas.py [raiz] [Faixas023::caso...]
"""
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada  # noqa: E402
import partida_real  # noqa: E402
import qml_023_abismo as abismo  # noqa: E402
import qml_025_laya as laya  # noqa: E402

API = laya.API.rstrip()[:-1] + "    signal conferirConsultas()\n    function comandoAtivo() { return false }\n}\n"

CENA = abismo.CENA[:abismo.CENA.index("    // ================================================================== Tempo")].replace(
    'name: "Abismo023"', 'name: "Faixas023"') + r"""
    // ---- O núcleo de mentira das Compras ----
    property var esperando: ({arquivos: [], notas: [], recusados: []})
    property int xmlEsperando: 0
    property int aConferir: 0
    property bool comCnpj: true
    property var chegou: ({compras: [], conflitos: [], erros: []})
    property var compras: []
    function nota(n, forn) {
        return {id: "n" + n, chave: "3526" + n, numero: String(n), serie: "1", arquivo: n + ".xml", arquivos: [n + ".xml"], emissao: "28/12/2026",
                emitenteNome: forn || "Freios Serra Azul Ltda", emitenteDocumento: "44.555.666/0001-81", destinatarioNome: "Oficina Boa Vista",
                destinatarioDocumento: "11.222.333/0001-81", lojaDocumento: "99.888.777/0001-66", lojaNome: "Loja", total: "1.250,00",
                itens: [{codigo: "FR-0142", descricao: "LONA DE FREIO SCANIA 124 DIANTEIRA", quantidade: "2", unidade: "JG", total: "480,00"}]}
    }
    function compra(id, forn, extra) {
        return Object.assign({id: id, situacao: "rascunho", autorizacao: "", podeLancar: true, emissao: "28/12/2026", fornecedor: forn, numero: "9" + id.length,
                              total: "980,00", itens: 3, pendentes: 0, naoLidas: 0}, extra || {})
    }
    function arquivo(nome, sumiu) { return {caminho: "/notas/" + nome, nome: nome, sumiu: sumiu === true} }
    function nasCompras() {
        const r = Object.assign({}, Api.respostas)
        r.menu = () => ok({todos: [{id: "pecas", nome: "Peças", pendencias: xmlEsperando}, {id: "compras", nome: "Compras"}], pausaXmlSegundos: 0})
        r.compras_listar = () => ok(compras)
        r.compras_contagem = () => ok({aguardandoAutorizacao: aConferir, negadas: 0})
        r.compras_espera = () => ok(esperando)
        r.compras_espera_guardar = () => ok({})
        r.compras_espera_nota = d => ok(esperando.notas.find(x => x.id === d.id))
        r.compras_espera_tirar = d => {
            esperando = {arquivos: esperando.arquivos.filter(a => !(d.arquivos || []).includes(a.caminho)),
                         notas: esperando.notas.filter(x => !(d.notas || []).includes(x.id)), recusados: d.recusados ? [] : esperando.recusados}
            return ok(esperando)
        }
        r.requisito_conferir = () => ok({satisfeito: comCnpj})
        r.compra_importar = () => {
            esperando = {arquivos: [], notas: esperando.notas.concat(chegou.conflitos), recusados: chegou.erros}
            return ok(chegou)
        }
        Api.respostas = r
        Api.chamados = []
    }
    function noModoSeguro(sim) { w.estado = Object.assign({}, w.estado, {modoSeguro: sim}) }
    function zerarCompras() {
        noModoSeguro(false)
        limpo()
        esperando = {arquivos: [], notas: [], recusados: []}
        xmlEsperando = 0; aConferir = 0; comCnpj = true; compras = []
        chegou = {compras: [], conflitos: [], erros: []}
        nasCompras()
    }
    function emCompras(props) { ir("TelaCompras", props); tryVerify(() => tela.buscou, 2000) }
    function importar() { tela.importar(["/notas/a.xml", "/notas/b.xml"]); wait(30) }

    // ---- O que está à vista ----
    function fraseDe(nome) { const i = item(nome); return i ? i.frase : "(não está na tela)" }
    function faixasAntigas() { return todos(raizDaJanela(), i => String(i).startsWith("CartaoNotificacao") && aVista(i)) }
    function semFaixa() { compare(faixasAntigas().length, 0, "SOBROU_A_FAIXA_ANTIGA") }
    function janelinha() { const l = Array.from(ServicosDaTela.janelinhasAbertas || []); return l.length ? l[l.length - 1] : null }
    function naJanelinha(nome) { return todos(janelinha().contentItem, i => i.objectName === nome && aVista(i))[0] || null }
    function botaoNaJanelinha(texto) { return todos(janelinha().contentItem, i => i.text === texto && i.tipo !== undefined && aVista(i))[0] || null }
    // Ela diz que abriu antes de o vão começar a andar para ela: só a partir daí vale esperar que ele pare.
    function abriuEssa(titulo) { tryVerify(() => janelinha() && janelinha().titulo === titulo && janelinha().opened && (!janelinha().noVao || partida.comFolha), 2000, "não abriu: " + titulo); parado(); wait(60) }
    function fecharComEsc() { const j = janelinha(); keyClick(Qt.Key_Escape); tryVerify(() => janelinha() !== j, 2000); wait(60) }
    function clicar(b) { verify(b, "o botão não está à vista"); parado(); prontoParaClique(b); wait(420); clicarOndeVe(b) }
    function noAviso(frase) { return todos(pilulaDe(frase), i => i.objectName === "botaoDoAviso" && i.visible)[0] || null }
    // O texto inteiro, sem corte, e dentro da largura da janela.
    function nadaCortado(raiz) {
        for (const t of todos(raiz, i => typeof i.text === "string" && i.text !== "" && i.truncated !== undefined && aVista(i))) {
            verify(!t.truncated, "CORTADO: " + t.text)
            const p = t.mapToItem(null, 0, 0)
            verify(p.x >= -0.5 && p.x + t.width <= Tema.largura + 0.5, "PASSOU_DA_JANELA: " + t.text)
        }
    }
    function semSobrepor(itens) {
        const r = itens.map(i => { const p = i.mapToItem(null, 0, 0); return {t: i.text, x: p.x, y: p.y, l: i.width, a: i.height} })
        for (let i = 0; i < r.length; ++i)
            for (let j = i + 1; j < r.length; ++j)
                verify(r[i].x + r[i].l <= r[j].x + 0.5 || r[j].x + r[j].l <= r[i].x + 0.5 || r[i].y + r[i].a <= r[j].y + 0.5 || r[j].y + r[j].a <= r[i].y + 0.5,
                       "SOBREPOS: " + r[i].t + " e " + r[j].t)
    }
    function partesDe(nome) { return todos(item(nome), i => aVista(i) && (i.objectName === "fraseDoTrabalho" || (i.tipo !== undefined && i.altura !== undefined))) }

    // ================================================================== Peças
    function test_pecas_a_frase_fica_ate_resolver() {
        zerarCompras()
        xmlEsperando = 3
        ir("TelaPecas")
        semFaixa()
        compare(fraseDe("faixaPendenciasXml"), "3 itens de XML esperam virar peça.")
        verify(!item("assistenteXmlSempre"), "dois botões para o mesmo lugar")
        compare(pilulas().length, 0, "ABRIR_A_TELA_CRIOU_AVISO")
        foto("pecas")
        // Clicar na frase não a tira, e reabrir a tela também não.
        clicarOndeVe(item("faixaPendenciasXml"), 20)
        wait(100)
        compare(quantos("aviso_esconder") + quantos("aviso_dispensar"), 0)
        ir("TelaPecas")
        compare(fraseDe("faixaPendenciasXml"), "3 itens de XML esperam virar peça.")
        compare(pilulas().length, 0)
        clicar(item("botaoPendenciasXml"))
        tryVerify(() => pilha().currentItem.objectName === "telaPendenciasXml" && !pilha().busy, 3000, "NAO_FOI_AO_ASSISTENTE")
        // Resolvidas, o atalho fica só no Início.
        xmlEsperando = 0
        ir("TelaPecas")
        verify(!item("faixaPendenciasXml"))
        verify(!item("assistenteXmlSempre"))
        xmlEsperando = 1
        ir("TelaPecas")
        compare(fraseDe("faixaPendenciasXml"), "1 item de XML espera virar peça.")
    }

    // ================================================================== Compras: o que só informa
    function test_o_resumo_da_importacao_vai_ao_abismo() {
        zerarCompras()
        emCompras()
        chegou = {compras: [{id: "a"}, {id: "b"}, {id: "c"}], conflitos: [], erros: [], pecasCadastradas: 2, jaEmCompras: 1}
        importar()
        aberto()
        compare(frases(), ["3 notas importadas. 2 peças novas. 1 nota já estava aqui."])
        verify(!noAviso(frases()[0]))
        semFaixa()
        verify(!aTela().some(t => t.includes("importada") || t.includes("Importação concluída")), "O_RESUMO_FICOU_NA_TELA")
        foto("compras_resumo")
        // Outra importação: troca no lugar, não empilha.
        chegou = {compras: [{id: "d"}, {id: "e"}], conflitos: [], erros: []}
        importar()
        parado()
        compare(frases(), ["2 notas importadas."], "EMPILHOU")
        fila.prazo = 500
        tryVerify(() => pilulas().length === 0, 5000, "O_QUE_SO_INFORMA_NAO_SAIU")
        fila.prazo = 10000
    }
    function test_item_a_decidir_espera_o_clique() {
        zerarCompras()
        emCompras()
        chegou = {compras: [{id: "a"}, {id: "b"}, {id: "c"}], conflitos: [], erros: [], pecasCadastradas: 2, pendenciasIdentificacao: 1, jaEmCompras: 1}
        importar()
        aberto()
        const f = "3 notas importadas. 2 peças novas. 1 item a decidir. 1 nota já estava aqui."
        compare(frases(), [f])
        fila.prazo = 300
        wait(900)
        compare(frases(), [f], "O_AVISO_COM_BOTAO_SUMIU")
        fila.prazo = 10000
        compare(noAviso(f).text, "Conferir itens")
        foto("compras_item_a_decidir")
        clicarOndeVe(noAviso(f))
        tryVerify(() => pilha().currentItem.objectName === "telaPendenciasXml" && !pilha().busy, 3000, "NAO_FOI_AO_ASSISTENTE")
    }
    function test_uma_nota_abre_a_compra() {
        zerarCompras()
        emCompras()
        chegou = {compras: [{id: "a"}], conflitos: [], erros: []}
        importar()
        tryVerify(() => Api.chamados.some(c => c.cmd === "compra_abrir" && c.dados.id === "a"), 3000, "NAO_ABRIU_A_COMPRA")
        verify(!frases().some(t => t.includes("importada")), "a Compra aberta já diz que ela entrou")
    }

    // ================================================================== Compras: os que não entraram
    function test_os_que_nao_entraram() {
        zerarCompras()
        emCompras()
        const erros = ["9425.xml: Este arquivo não é uma nota fiscal eletrônica.", "notas de dezembro.zip: Não consegui abrir. Ele pode estar incompleto."]
        chegou = {compras: [{id: "a"}, {id: "b"}], conflitos: [], erros: erros, pecasCadastradas: 1}
        importar()
        aberto()
        const naTela = "2 arquivos não entraram.", f = naTela
        compare(frases(), [f])
        compare(pilulas()[0].tipo, "erro")
        semFaixa()
        // O motivo não mora mais na tela; a frase, sim, com o mesmo caminho.
        verify(!aTela().some(t => t.includes("nota fiscal eletrônica")))
        compare(fraseDe("faixaNaoEntraram"), naTela)
        foto("compras_nao_entraram")
        clicarOndeVe(noAviso(f))
        abriuEssa("Arquivos que não entraram")
        compare(fila.total, 0)
        for (let i = 0; i < 2; ++i) compare(naJanelinha("recusaCompra" + i).nomeDaLinha, erros[i])
        compare(naJanelinha("oQueEntrou").text, "O resto deu certo: 2 notas importadas. 1 peça nova.")
        nadaCortado(janelinha().contentItem)
        foto("janelinha_nao_entraram")
        // Fechar não apaga; sair e voltar também não.
        fecharComEsc()
        compare(quantos("compras_espera_tirar"), 0)
        emCompras()
        compare(fraseDe("faixaNaoEntraram"), naTela)
        compare(pilulas().length, 0, "REABRIR_REPETIU_O_AVISO")
        clicar(item("botaoVerMotivos"))
        abriuEssa("Arquivos que não entraram")
        clicar(botaoNaJanelinha("Tirar da lista"))
        tryVerify(() => !janelinha(), 2000, "A_JANELINHA_VAZIA_FICOU")
        compare(Api.chamados.filter(c => c.cmd === "compras_espera_tirar").pop().dados.motivosVistos, erros)
        verify(!item("faixaNaoEntraram"))
    }
    // Vistos e tirados da lista pela própria tela, o aviso deles sai junto: o botão dele não teria mais o que mostrar.
    function test_o_aviso_sai_com_os_motivos() {
        zerarCompras()
        emCompras()
        chegou = {compras: [{id: "a"}, {id: "b"}], conflitos: [], erros: ["9425.xml: Este arquivo não é uma nota fiscal eletrônica."]}
        importar()
        aberto()
        compare(frases(), ["1 arquivo não entrou."])
        clicar(item("botaoVerMotivos"))
        abriuEssa("Arquivos que não entraram")
        compare(frases().length, 0, "ao abrir os motivos, a faixa já cumpriu sua função")
        verify(tela.temMotivos, "a lista continua disponível até a confirmação")
        clicar(botaoNaJanelinha("Tirar da lista"))
        tryVerify(() => !janelinha(), 2000)
        tryVerify(() => pilulas().length === 0, 2000, "O_AVISO_FICOU")
        // O resumo de outra importação não sai por engano quando a tela relê o que espera.
        chegou = {compras: [{id: "c"}, {id: "d"}], conflitos: [], erros: []}
        importar()
        aberto()
        tela.lerEspera()
        wait(100)
        compare(frases(), ["2 notas importadas."], "O_RESUMO_SAIU_ANTES_DA_HORA")
    }
    // Um arquivo entra e o outro não: a tela da vez já é a da nota. O aviso diz onde está o motivo, o botão o mostra dali
    // mesmo, e de volta a Compras ele não parece ser daquela nota.
    function test_um_entra_e_outro_nao() {
        zerarCompras()
        emCompras()
        chegou = {compras: [{id: "a"}], conflitos: [], erros: ["9425.xml: Este arquivo não é uma nota fiscal eletrônica."]}
        Api.respostas = Object.assign({}, Api.respostas, {compra_abrir: () => ok({id: "a", situacao: "rascunho", numero: "123",
            fornecedor: "Freios Serra Azul Ltda", fornecedorDocumento: "", fornecedorCidade: "", natureza: "", totalProdutos: "", frete: "", ipi: "", icmsSt: "",
            desconto: "", total: "10,00", custoTotal: "", itens: [], duplicatas: [], freteExtra: "", observacoes: "", atualizarPrecos: true, gerarPagar: false,
            assinaturaTexto: "", autorizacaoTexto: "", autorizacao: "", avisoDestinatario: "", chave: "", pendentes: 0, novas: 0, ignorados: 0, parcelasPagar: 0,
            podeLancar: true})})
        const compras = tela, f = "1 arquivo não entrou. O motivo está em Compras."
        importar()
        tryVerify(() => pilha().currentItem !== compras && !pilha().busy, 3000, "NAO_ABRIU_A_COMPRA")
        aberto()
        compare(pilulas().map(p => p.frase), [f])
        foto("compras_um_nao_entrou")
        pilha().pop()
        tryVerify(() => pilha().currentItem === compras && !pilha().busy, 3000)
        parado()
        compare(pilulas().map(p => p.frase), [f], "PARECE_SER_DAQUELA_NOTA")
        clicarOndeVe(noAviso(f))
        abriuEssa("Arquivos que não entraram")
        compare(naJanelinha("recusaCompra0").nomeDaLinha, "9425.xml: Este arquivo não é uma nota fiscal eletrônica.")
    }
    function test_muitos_motivos_rolam_e_os_botoes_ficam() {
        zerarCompras()
        const l = []
        for (let i = 1; i <= 40; ++i) l.push("nota-" + i + ".xml: Este arquivo não é uma nota fiscal eletrônica. Peça ao fornecedor o arquivo da nota e importe de novo.")
        esperando = {arquivos: [], notas: [], recusados: l}
        emCompras({vista: "nao_entraram"})
        abriuEssa("Arquivos que não entraram")
        const lista = naJanelinha("listaArquivosNaoEntraram"), b = botaoNaJanelinha("Tirar da lista")
        compare(lista.count, 40)
        verify(lista.contentHeight > lista.height && lista.height > 150)
        verify(b.mapToItem(null, 0, b.height).y <= Tema.altura, "O_BOTAO_SAIU_DA_JANELA")
        foto("janelinha_muitos_motivos")
        lista.positionViewAtEnd()
        wait(60)
        verify(naJanelinha("recusaCompra39"))
        nadaCortado(janelinha().contentItem)
    }

    // ================================================================== Compras: o trabalho parado
    function test_arquivos_que_esperam() {
        zerarCompras()
        comCnpj = false
        esperando = {arquivos: [arquivo("9425.xml"), arquivo("notas de dezembro da Distribuidora Paulista de Autopeças.zip"), arquivo("9431.xml"), arquivo("9400.xml", true)],
                     notas: [], recusados: []}
        emCompras()
        semFaixa()
        compare(fraseDe("faixaEsperandoImportar"), "3 arquivos esperam o CNPJ da loja. 1 não está mais no lugar.")
        compare(pilulas().length, 0, "ABRIR_A_TELA_CRIOU_AVISO")
        foto("compras_esperando")
        clicar(item("botaoVerArquivosQueEsperam"))
        abriuEssa("Arquivos que esperam")
        compare([0, 1, 2, 3].map(i => naJanelinha("arquivoQueEspera" + i).nomeDaLinha),
                ["9425.xml", "notas de dezembro da Distribuidora Paulista de Autopeças.zip", "9431.xml", "9400.xml, não está mais no lugar"])
        nadaCortado(janelinha().contentItem)
        foto("janelinha_esperando")
        fecharComEsc()
        compare(esperando.arquivos.length, 4, "FECHAR_APAGOU")
        // Com o CNPJ, falta só a decisão; o botão importa os que existem.
        comCnpj = true
        emCompras()
        compare(fraseDe("faixaEsperandoImportar"), "3 arquivos esperam para ser importados. 1 não está mais no lugar.")
        clicar(item("botaoImportarAgora"))
        compare(Api.chamados.filter(c => c.cmd === "compra_importar").pop().dados.caminhos, ["/notas/9425.xml",
                "/notas/notas de dezembro da Distribuidora Paulista de Autopeças.zip", "/notas/9431.xml"])
        tryVerify(() => !item("faixaEsperandoImportar"), 1000)
        // Só os que sumiram: nada para importar, e dá para tirar.
        esperando = {arquivos: [arquivo("9400.xml", true)], notas: [], recusados: []}
        emCompras()
        compare(fraseDe("faixaEsperandoImportar"), "1 arquivo não está mais no lugar.")
        verify(!item("botaoImportarAgora"))
        clicar(item("botaoVerArquivosQueEsperam"))
        abriuEssa("Arquivos que esperam")
        verify(!botaoNaJanelinha("Importar agora"))
        clicar(botaoNaJanelinha("Tirar da lista"))
        tryVerify(() => !janelinha(), 2000)
        compare(esperando.arquivos.length, 0)
        verify(!item("faixaEsperandoImportar"))
    }
    function test_notas_de_outro_cnpj() {
        zerarCompras()
        const l = []
        for (let i = 0; i < 12; ++i) l.push(nota(9420 + i, i % 2 ? "Distribuidora Paulista de Autopeças e Componentes para Caminhões Ltda" : "Freios Serra Azul Ltda"))
        l[1].arquivos = ["9421.xml", "copia de 9421.xml"]
        esperando = {arquivos: [], notas: l, recusados: []}
        emCompras()
        semFaixa()
        compare(fraseDe("faixaNotasDeOutroCnpj"), "12 notas são de outro CNPJ.")
        compare(pilulas().length, 0, "ABRIR_A_TELA_CRIOU_AVISO")
        clicar(item("botaoVerNotasDeOutroCnpj"))
        abriuEssa("Notas de outro CNPJ")
        const lista = naJanelinha("listaNaoImportadas")
        compare(lista.count, 12)
        nadaCortado(janelinha().contentItem)
        verify(naJanelinha("notaDeOutroCnpj1").nomeDaLinha.includes("copia de 9421.xml"))
        foto("janelinha_outro_cnpj")
        // Arrastar a lista rola: não abre a nota nem descarta.
        const pega = naJanelinha("notaDeOutroCnpj1"), de = lista.contentY
        mousePress(pega, 60, 20)
        for (let i = 1; i <= 8; ++i) { mouseMove(pega, 60, 20 - 12 * i); wait(16) }
        mouseRelease(pega, 60, -76)
        wait(500)
        verify(lista.contentY > de + 20, "O_ARRASTO_NAO_ROLOU " + lista.contentY)
        compare([janelinha().titulo, esperando.notas.length], ["Notas de outro CNPJ", 12], "O_ARRASTO_AGIU")
        // Descartar no meio da lista: ela não volta ao começo, e o abismo diz qual foi.
        lista.contentY = lista.originY + 300
        wait(60)
        const linhaDa = n => todos(lista, i => i.objectName === "notaDeOutroCnpj" + n)[0]
        const naLista = n => linhaDa(n).mapToItem(lista, 0, 0).y
        const onde = naLista(5)
        const linha = linhaDa(6)
        clicar(todos(linha, i => i.text === "Descartar" && i.tipo !== undefined)[0])
        compare(esperando.notas.length, 11)
        verify(!esperando.notas.some(x => x.id === "n9426"), "DESCARTOU_OUTRA")
        tryCompare(lista, "count", 11)
        wait(60)
        verify(Math.abs(naLista(5) - onde) <= 1, "A_LISTA_ANDOU " + naLista(5) + " e era " + onde)
        aberto()
        compare(frases(), ["A nota 9426 foi descartada."])
        // O clique na nota a mostra por cima; ao fechar, a lista continua ali.
        clicar(todos(lista, i => i.objectName === "notaDeOutroCnpj5" )[0])
        abriuEssa("CNPJ da nota é diferente")
        foto("conflito_por_cima_da_lista")
        fecharComEsc()
        compare(janelinha().titulo, "Notas de outro CNPJ")
        fecharComEsc()
        compare(esperando.notas.length, 11, "FECHAR_DESCARTOU")
        compare(fraseDe("faixaNotasDeOutroCnpj"), "11 notas são de outro CNPJ.")
    }
    function test_importar_nota_de_outro_cnpj() {
        zerarCompras()
        emCompras()
        chegou = {compras: [{id: "a"}, {id: "b"}], conflitos: [nota(9425)], erros: []}
        importar()
        abriuEssa("CNPJ da nota é diferente")
        compare(frases(), ["2 notas importadas. 1 nota é de outro CNPJ e não entrou."])
        semFaixa()
        compare(naJanelinha("faixaConflitoCnpj").text, "O destinatário da nota 9425 não é a loja. A nota não foi importada e o CNPJ da loja não muda.")
        nadaCortado(janelinha().contentItem)
        foto("conflito")
        fecharComEsc()
        compare(fraseDe("faixaNotasDeOutroCnpj"), "1 nota é de outro CNPJ.")
        // A última descartada na própria janelinha da nota: a frase sai da tela.
        clicar(item("botaoVerNotasDeOutroCnpj"))
        abriuEssa("Notas de outro CNPJ")
        clicar(naJanelinha("notaDeOutroCnpj0"))
        abriuEssa("CNPJ da nota é diferente")
        clicar(botaoNaJanelinha("Descartar nota"))
        tryVerify(() => !janelinha(), 2000, "A_LISTA_VAZIA_FICOU")
        verify(!item("faixaNotasDeOutroCnpj"))
        verify(frases().includes("A nota 9425 foi descartada."))
    }
    function test_conferencia_da_nota() {
        zerarCompras()
        aConferir = 2
        compras = [compra("k1", "Freios Serra Azul Ltda", {podeLancar: false}), compra("k22", "Distribuidora Paulista de Autopeças")]
        emCompras()
        semFaixa()
        compare(fraseDe("faixaConferencia"), "2 notas esperam a conferência no portal da NF-e.")
        compare(pilulas().length, 0, "ABRIR_A_TELA_CRIOU_AVISO")
        foto("compras_conferencia")
        clicar(item("botaoVerConferencia"))
        compare(tela.filtro, "aguardando_autorizacao")
        verify(fraseDe("faixaConferencia").startsWith("Clique em Conferir na nota para copiar a chave"))
        nadaCortado(item("faixaConferencia"))
        foto("compras_conferencia_filtrada")
        clicar(item("botaoMostrarTodasConferencia"))
        compare(tela.filtro, "")
        // As notas de outro CNPJ não escondem mais a conferência nem os filtros.
        esperando = {arquivos: [], notas: [nota(1)], recusados: []}
        emCompras()
        verify(item("faixaConferencia") && item("faixaNotasDeOutroCnpj"))
    }
    function test_o_inicio_leva_direto_ao_que_espera() {
        zerarCompras()
        esperando = {arquivos: [arquivo("1.xml")], notas: [nota(1)], recusados: ["2.xml: Falhou."]}
        for (const [vista, titulo] of [["esperando", "Arquivos que esperam"], ["outro_cnpj", "Notas de outro CNPJ"], ["nao_entraram", "Arquivos que não entraram"]]) {
            emCompras({vista: vista})
            abriuEssa(titulo)
            fecharComEsc()
            // Só na chegada: voltar de outra tela não a abre de novo.
            w.abrir("TelaVender", {})
            tryVerify(() => String(pilha().currentItem).includes("TelaVender") && !pilha().busy, 3000)
            pilha().pop()
            tryVerify(() => pilha().currentItem === tela && !pilha().busy, 3000)
            wait(200)
            verify(!janelinha(), "ABRIU_DE_NOVO " + vista)
        }
        esperando = {arquivos: [], notas: [], recusados: []}
        emCompras({vista: "esperando"})
        wait(200)
        verify(!janelinha())
    }

    // ================================================================== Os conteúdos dos avisos
    // Cada um é só o conteúdo: a largura, a altura e a superfície vêm do lugar que o mostra, e os botões são de quem mostra.
    Component {
        id: lugarQualquer
        Rectangle {
            property Item conteudo: Array.from(children).find(c => c.titulo !== undefined) || null
            palette.window: color
            height: conteudo ? conteudo.height : 0
        }
    }
    readonly property var osConteudos: ({
        ArquivosNaoEntraram: {titulo: "Arquivos que não entraram", botoes: ["Tirar da lista"], lista: true,
            com: () => ({motivos: ["9400.xml: Este arquivo não é uma nota fiscal eletrônica.", "O arquivo sumiu."], oQueEntrou: "2 notas importadas."}), vazio: c => c.motivos = []},
        ArquivosQueEsperam: {titulo: "Arquivos que esperam", botoes: ["Importar agora", "Desistir"], lista: true,
            com: () => ({nomes: ["9425.xml", "35261112345678000199550010000094311000094317-nota-fiscal-eletronica.xml"], sumidos: ["9431.xml"]}),
            vazio: c => { c.nomes = []; c.sumidos = [] }},
        NotasDeOutroCnpj: {titulo: "Notas de outro CNPJ", botoes: [], lista: true, com: () => ({notas: [nota(9420), nota(9421)]}), vazio: c => c.notas = []},
        ConflitoCnpj: {titulo: "CNPJ da nota é diferente", botoes: ["Conferir nota", "Descartar nota"], com: () => ({conflito: nota(9425), conferindo: true})}
    })
    function solto(nome, largura, cor, props) {
        const lugar = createTemporaryObject(lugarQualquer, w.contentItem, {width: largura, color: cor, z: 9999})
        const tipo = Qt.createComponent("rustinho", nome)
        compare(tipo.status, Component.Ready, tipo.errorString())
        const c = tipo.createObject(lugar, Object.assign({width: largura}, props))
        verify(c && c.parent === lugar, "PRECISA_DE_UMA_JANELINHA: " + nome)
        lugar.conteudo = c
        waitForPolish(w); wait(60)
        return c
    }
    function test_o_conteudo_serve_em_qualquer_lugar_data() {
        const l = []
        for (const nome of Object.keys(osConteudos))
            for (const tema of ["dely", "dely_noite", "cerejeira", "cerejeira_noite"])
                l.push({tag: nome + " " + tema, nome: nome, tema: tema})
        return l
    }
    function test_o_conteudo_serve_em_qualquer_lugar(d) {
        const qual = osConteudos[d.nome]
        Tema.tema = d.tema
        for (const cor of ["black", "white"])
            for (const largura of [900, 300]) {
                const c = solto(d.nome, largura, cor, qual.com()), onde = " em " + cor + ", " + largura
                compare(c.titulo, qual.titulo)
                compare(Array.from(c.botoes).map(b => b.nome.replace("Esconder os itens", "Conferir nota")), qual.botoes)
                verify(c.botoes.every(b => typeof b.fazer === "function" && ["principal", "secundario", "perigoSuave"].includes(b.tipo)))
                verify(c.implicitHeight > 80 && Math.abs(c.height - c.implicitHeight) < 1, "A_ALTURA_NAO_VEM_DO_CONTEUDO")
                const letras = todos(c, i => i.truncated !== undefined && i.text && aVista(i))
                verify(letras.length > 2)
                for (const t of letras) {
                    verify(!t.truncated && t.contentWidth <= t.width + 1 && t.mapToItem(c, t.width, 0).x <= largura + 0.5, "CORTADO: " + t.text + onde)
                    verify(Tema.paletas.contraste(t.color, t.palette.window) >= 4.5, "NAO_DA_PARA_LER: " + t.text + " " + t.color + " sobre " + t.palette.window + onde)
                }
                semSobrepor(letras)
                // Nenhum botão do rodapé mora nele, só os da linha de cada nota.
                compare(todos(c, i => qual.botoes.includes(i.text) && i.tipo !== undefined).length, 0, "OS_BOTOES_SAO_DE_QUEM_MOSTRA")
                c.parent.destroy()
                wait(0)
            }
        Tema.tema = "dely"
    }
    function test_o_conteudo_diz_quando_terminou() {
        for (const nome of Object.keys(osConteudos)) {
            const qual = osConteudos[nome], c = solto(nome, 700, "black", qual.com()), passos = []
            c.terminou.connect(() => passos.push("terminou"))
            for (const s of ["tirarDaLista", "importarAgora", "desistir", "descartar"])
                if (typeof c[s] === "function")
                    c[s].connect(() => passos.push(s))
            // O que fica aberto não se recolhe com o clique; o que acaba se recolhe antes de a ação começar.
            for (let i = 0; i < c.botoes.length; ++i)
                c.escolher(i)
            compare(passos, {ArquivosNaoEntraram: ["tirarDaLista"], ArquivosQueEsperam: ["terminou", "importarAgora", "desistir"], NotasDeOutroCnpj: [],
                             ConflitoCnpj: ["terminou", "descartar"]}[nome], nome)
            if (nome === "ConflitoCnpj") {
                verify(!c.conferindo, "o primeiro botão mostra e esconde os itens")
                c.escolher(1)
                compare(passos.filter(p => p === "descartar").length, 1, "DESCARTOU_DUAS_VEZES")
            }
            if (!qual.vazio)
                continue
            passos.length = 0
            qual.vazio(c)
            compare(passos, ["terminou"], "VAZIO_E_ABERTO: " + nome)
        }
    }
    function test_faltando_altura_so_a_lista_rola() {
        const muitos = {motivos: Array.from({length: 30}, (_, i) => (9400 + i) + ".xml: Este arquivo não é uma nota fiscal eletrônica.")}
        const c = solto("ArquivosNaoEntraram", 600, "black", muitos), lista = c.lista.listaDoQuadro, tudo = c.implicitHeight
        verify(tudo > 1000 && c.alturaMinima < 260, "a altura mínima: " + c.alturaMinima)
        c.height = 400
        wait(60)
        compare(c.implicitHeight, tudo, "a altura que ele pede não muda com a que recebe")
        verify(lista.contentHeight > lista.height + 100 && lista.interactive, "A_LISTA_NAO_ROLA")
        const pe = todos(c, i => i.text === "Confira os arquivos e importe de novo.")[0]
        verify(pe.mapToItem(c, 0, pe.height).y <= 400.5, "O_PE_SAIU_DA_VISTA")
        lista.positionViewAtEnd()
        verify(todos(c, i => i.objectName === "recusaCompra29").length === 1)
    }

    // ================================================================== Modo seguro
    // A frase do núcleo (`do_modo_seguro`, em avisos.rs), letra por letra: em toda tela, o defeito é dito de um jeito só.
    readonly property string doSeguro: "O banco de dados deste caixa tem um problema. O Rustinho bloqueou a gravação. Restaure um backup bom ou chame o suporte."
    readonly property string semGerente: "O banco de dados deste caixa tem um problema. O Rustinho bloqueou a gravação. Chame o gerente para restaurar um backup bom."
    function faixaDoAlto() { return todos(w.contentItem, i => i.objectName === "faixaModoSeguro" && aVista(i))[0] || null }
    // Ele é uma pílula presa: fica embaixo dos avisos, fora da fila e da parte que rola.
    function presas() { return partida.presas() }
    function presaDe(t) { return presas().find(p => p.texto === t) || null }
    function vistas() { return pilulas().concat(presas()).map(p => p.frase) }
    function botaoDoSeguro() { const p = presaDe(doSeguro) || presaDe(semGerente); return p ? todos(p, i => i.objectName === "botaoDoAviso" && i.visible)[0] || null : null }
    function test_modo_seguro_mora_no_abismo() {
        zerarCompras()
        noModoSeguro(true)
        for (const qual of ["TelaPecas", "TelaCompras", "TelaVender"]) {
            ir(qual)
            compare(faixaDoAlto(), null, "FICOU_A_FAIXA_DO_ALTO em " + qual)
            aberto()
            fuzzyCompare(pilha().mapToItem(null, 0, 0).y, 0, 0.5, "A_TELA_NAO_COMECA_NO_ALTO")
            compare(vistas(), [doSeguro], qual)
            nadaCortado(presaDe(doSeguro))
            // O clique não o dispensa, e o tempo também não.
            clicarOndeVe(presaDe(doSeguro), 40)
            wait(500)
            compare(vistas(), [doSeguro], "O_CLIQUE_DISPENSOU")
            compare(botaoDoSeguro().text, "Restaurar um backup")
        }
        fila.andar(60000, fila.vivas())
        compare(vistas(), [doSeguro], "O_TEMPO_DISPENSOU")
        // Os outros avisos ficam acima dele, e saem sem o levar junto.
        w.avisar("O valor não confere.", "erro")
        tryVerify(() => vistas().length === 2)
        parado()
        compare(vistas(), ["O valor não confere.", doSeguro])
        foto("modo_seguro_com_outro")
        clicarOndeVe(pilulaDe("O valor não confere."), 40)
        tryVerify(() => vistas().length === 1, 2000)
        // Acabou o defeito: ele sai, e a tela volta a ser uma só.
        noModoSeguro(false)
        fechado()
        compare(vistas(), [])
    }
    // Dono, 30/12/2026: sozinho, o vão do modo seguro fica encostado no pé da janela, sem nada da tela embaixo dele. Com outro
    // aviso, o vão é um só, no lugar de sempre, e volta ao pé quando ele fica sozinho.
    function conferirNoPe(onde) {
        parado()
        fuzzyCompare(partida.corteAgora + partida.vao, w.height, 0.5, "SOBROU_TELA_EMBAIXO em " + onde)
        // A tela inteira está acima do vão, e a pílula aparece inteira embaixo dela.
        fuzzyCompare(pilha().mapToItem(null, 0, pilha().height).y, partida.corteAgora, 0.5, "A_TELA_FOI_CORTADA em " + onde)
        const p = presaDe(doSeguro), y = visto(p, 0, 0).y
        verify(y >= partida.corteAgora && y + p.height <= w.height, "A_PILULA_SAIU_DO_VAO em " + onde)
    }
    function test_modo_seguro_no_pe_da_janela_data() { return [[1366, 768], [1920, 1080], [420, 700], [340, 480]].map(t => ({tag: t.join("x"), l: t[0], a: t[1]})) }
    function test_modo_seguro_no_pe_da_janela(d) {
        zerarCompras()
        tamanho(d.l, d.a)
        ir("TelaVender")
        noModoSeguro(true)
        // Já abre no pé: em nenhum instante aparece tela embaixo do vão.
        let quadros = 0
        tryVerify(() => {
            if (partida.vao > 0 && partida.movendo) {
                quadros++
                verify(Math.abs(partida.corteAgora + partida.vao - w.height) <= 1, "ABRIU_NO_MEIO " + partida.corteAgora + " + " + partida.vao)
            }
            return partida.aberto && !partida.movendo
        }, 3000)
        verify(quadros > 0, "não vi o vão abrindo")
        for (const qual of ["TelaVender", "TelaCompras"]) {
            ir(qual)
            aberto()
            conferirNoPe(qual)
        }
        foto("modo_seguro_no_pe_" + d.tag)
        w.avisar("O valor não confere.", "erro")
        tryVerify(() => vistas().length === 2)
        parado()
        compare(vistas(), ["O valor não confere.", doSeguro])
        const embaixo = w.height - partida.corteAgora - partida.vao
        // Na menor janela, os dois à vista não deixam tela embaixo: o vão encosta no pé, sem cortar nada, e a tela fica em cima.
        if (d.a > 480)
            verify(embaixo > 20, "O_VAO_FICOU_NO_PE_COM_OUTRO_AVISO: " + embaixo)
        else
            verify(partida.corteAgora > 144 && pilha().mapToItem(null, 0, pilha().height).y <= partida.corteAgora + 0.5, "A_TELA_FOI_CORTADA " + partida.corteAgora)
        for (const p of pilulas().concat(presas())) {
            const y = visto(p, 0, 0).y
            verify(y >= partida.corteAgora && y + p.height <= partida.corteAgora + partida.vao, "A_PILULA_SAIU_DO_VAO " + p.texto)
        }
        foto("modo_seguro_com_outro_" + d.tag)
        clicarOndeVe(pilulaDe("O valor não confere."), 40)
        tryVerify(() => vistas().length === 1, 2000)
        conferirNoPe("a volta")
        noModoSeguro(false)
        fechado()
    }
    function test_modo_seguro_leva_ao_backup() {
        zerarCompras()
        Api.respostas.backup_ler = () => ok(n.backup)
        noModoSeguro(true)
        ir("TelaVender")
        aberto()
        clicarOndeVe(botaoDoSeguro())
        tryVerify(() => String(pilha().currentItem).includes("TelaConfiguracoes") && pilha().currentItem.secao === "backup" && !pilha().busy, 3000, "NAO_FOI_AO_BACKUP")
        // A própria pílula passa a guiar a restauração. Saindo de Backup, ela volta a oferecer o botão.
        tryVerify(() => presas().length === 1 && presas()[0].texto.includes("Abrir outro arquivo"), 5000, "SAIU_COM_O_BOTAO")
        parado()
        compare(vistas().indexOf(presas()[0].frase), vistas().length - 1)
        compare(vistas().filter(f => f === doSeguro || f === presas()[0].frase).length, 1)
        const profundidade = pilha().depth
        pilha().currentItem.secao = "aparencia"
        tryVerify(() => botaoDoSeguro(), 2000)
        parado()
        clicarOndeVe(botaoDoSeguro())
        tryVerify(() => pilha().currentItem.secao === "backup", 3000)
        compare(pilha().depth, profundidade, "ABRIU_CONFIGURACOES_POR_CIMA")
    }
    function test_modo_seguro_na_entrada_e_na_troca_de_pessoa() {
        zerarCompras()
        const quem = w.estado.usuario
        ir("TelaVender")
        noModoSeguro(true)
        aberto()
        // Sem ninguém dentro, não há o que abrir: ele fica, sem o botão. Quem entra depois o encontra, com o botão.
        w.estado = Object.assign({}, w.estado, {usuario: null})
        ir("TelaEntrar")
        tryVerify(() => presaDe(semGerente) && !botaoDoSeguro(), 2000, "SUMIU_NA_ENTRADA")
        parado()
        wait(700)
        compare(vistas(), [semGerente])
        compare(todos(presaDe(semGerente), i => i.objectName === "botaoDoAviso" && i.visible).length, 0, "BOTAO_SEM_NINGUEM")
        foto("modo_seguro_entrada")
        w.estado = Object.assign({}, w.estado, {usuario: Object.assign({}, quem, {id: "outra", nome: "Outra"})})
        ir("TelaVender")
        tryVerify(() => presaDe(doSeguro) && botaoDoSeguro(), 2000, "SAIU_NA_TROCA_DE_PESSOA")
        wait(700)
        compare(vistas(), [doSeguro])
        w.estado = Object.assign({}, w.estado, {usuario: quem})
    }
    // O núcleo também manda o aviso do banco com defeito ao Início: lá, ele é o mesmo, e aparece uma vez só.
    function test_modo_seguro_e_o_aviso_do_inicio_sao_um_so() {
        zerarCompras()
        const r = Object.assign({}, Api.respostas), doNucleo = [{id: "banco_defeito", classe: "estado", categoria: "critica", grave: true, frase: doSeguro,
            assunto: "banco_defeito", marca: "", botoes: [{nome: "Restaurar um backup", acao: "abrir", funcao: "configuracoes", secao: "backup"}]}]
        r.avisos_do_dia = p => ok(p.comDispensados ? {avisos: doNucleo, dispensados: []} : doNucleo)
        Api.respostas = r
        noModoSeguro(true)
        w.trocarPara("TelaInicio", {})
        tryVerify(() => pilha().currentItem && pilha().currentItem.objectName === "telaInicio" && !pilha().busy, 3000)
        tryVerify(() => Api.chamados.some(c => c.cmd === "avisos_do_dia"), 2000, "O_INICIO_NAO_LEU")
        aberto()
        wait(300)
        compare(vistas(), [doSeguro], "DUAS_PILULAS_DO_MESMO_DEFEITO")
        ir("TelaVender")
        compare(vistas(), [doSeguro], "SAIU_COM_O_INICIO")
    }
    // A reserva: sem o abismo, a faixa do alto, como antes, e uma coisa só.
    function test_modo_seguro_sem_o_abismo() {
        zerarCompras()
        ir("TelaCompras")
        noModoSeguro(true)
        aberto()
        w.abismoLigado = false
        const f = faixaDoAlto()
        verify(f, "SEM_AVISO_NENHUM")
        wait(400)
        compare(cartao().ativo, false, "DITO_DUAS_VEZES")
        verify(pilha().mapToItem(null, 0, 0).y >= f.mapToItem(null, 0, f.height).y, "TAPOU_O_TRABALHO")
        mouseClick(f, 40, 14)
        wait(300)
        verify(faixaDoAlto(), "O_CLIQUE_DISPENSOU")
        nadaCortado(f)
        w.abismoLigado = true
        tryVerify(() => presaDe(doSeguro) && !faixaDoAlto(), 2000)
        parado()
    }
    function test_modo_seguro_bonito_data() {
        return ["dely", "dely_noite", "cerejeira", "cerejeira_noite"].map(t => ({tag: t, tema: t, l: 1366, a: 768}))
            .concat([[340, 480], [420, 700], [900, 560], [1920, 1080]].map(t => ({tag: t[0] + "x" + t[1], tema: "dely", l: t[0], a: t[1]})))
    }
    function test_modo_seguro_bonito(d) {
        zerarCompras()
        compras = [compra("k1", "Freios Serra Azul Ltda", {podeLancar: false}), compra("k22", "Distribuidora Paulista de Autopeças")]
        Tema.tema = d.tema
        noModoSeguro(true)
        tamanho(d.l, d.a)
        ir("TelaCompras")
        aberto()
        compare(vistas(), [doSeguro])
        nadaCortado(presaDe(doSeguro))
        semSobrepor(todos(presaDe(doSeguro), i => aVista(i) && (i.objectName === "botaoDoAviso" || (i.text === doSeguro && i.tipo === undefined))))
        foto("modo_seguro_" + d.tag)
        Tema.tema = "dely"
    }

    // ================================================================== Beleza: temas e tamanhos
    function tudoParado() {
        zerarCompras()
        comCnpj = false
        aConferir = 2
        xmlEsperando = 3
        compras = [compra("k1", "Freios Serra Azul Ltda", {podeLancar: false}), compra("k22", "Distribuidora Paulista de Autopeças")]
        esperando = {arquivos: [arquivo("9425.xml"), arquivo("9431.xml")], notas: [nota(9420), nota(9421)], recusados: ["9400.xml: Este arquivo não é uma nota fiscal eletrônica."]}
    }
    function test_nos_quatro_temas() {
        for (const tema of ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]) {
            tudoParado()
            Tema.tema = tema
            ir("TelaPecas")
            foto("pecas_" + tema)
            const xml = item("botaoPendenciasXml")
            verify(Tema.paletas.contraste(xml.corTexto, xml.superficieDoTexto) >= 4.5, "SEM_CONTRASTE em " + tema)
            emCompras()
            // Os dois cartões alinham as ações pela direita. As frases sob os filtros usam a mesma coluna.
            const direita = b => Math.round(item(b).mapToItem(null, item(b).width, 0).x)
            compare(direita("botaoImportarAgora"), direita("botaoVerNotasDeOutroCnpj"))
            const xs = ["botaoVerMotivos", "botaoVerConferencia"].map(b => Math.round(item(b).mapToItem(null, 0, 0).x))
            compare(new Set(xs).size, 1, "BOTOES_DESALINHADOS " + xs)
            foto("compras_" + tema)
            clicar(item("botaoVerNotasDeOutroCnpj"))
            abriuEssa("Notas de outro CNPJ")
            foto("notas_" + tema)
            fecharComEsc()
        }
        Tema.tema = "dely"
    }
    function test_na_janela_estreita_data() { return [{tag: "340x480", l: 340, a: 480}, {tag: "420x700", l: 420, a: 700}, {tag: "900x560", l: 900, a: 560}, {tag: "1920x1080", l: 1920, a: 1080}] }
    function test_na_janela_estreita(d) {
        tudoParado()
        tamanho(d.l, d.a)
        for (const [qual, nomes] of [["TelaPecas", ["faixaPendenciasXml"]], ["TelaCompras", ["faixaEsperandoImportar", "faixaNaoEntraram", "faixaNotasDeOutroCnpj", "faixaConferencia"]]]) {
            ir(qual)
            wait(100)
            foto(qual + "_" + d.tag)
            // Na menor janela, quem lembra da conferência é a pílula do filtro, e o "Importar agora" está na janelinha dos arquivos.
            const menor = d.a < 560 && d.l < 760
            if (menor && qual === "TelaCompras")
                verify(aTela().includes("Aguardando conferência · 2"))
            for (const f of nomes.filter(f => !menor || f !== "faixaConferencia")) {
                verify(item(f), "sumiu: " + f)
                nadaCortado(item(f))
                semSobrepor(partesDe(f))
            }
            const lista = todos(tela, i => i.objectName === (qual === "TelaPecas" ? "listaDePecas" : "listaDeCompras"))[0]
            verify(lista.mapToItem(null, 0, 0).y < d.a, "A_LISTA_SAIU_DA_JANELA")
        }
        for (const [botao, titulo] of [["botaoVerArquivosQueEsperam", "Arquivos que esperam"], ["botaoVerMotivos", "Arquivos que não entraram"], ["botaoVerNotasDeOutroCnpj", "Notas de outro CNPJ"]]) {
            clicar(item(botao))
            abriuEssa(titulo)
            nadaCortado(janelinha().contentItem)
            semSobrepor(todos(janelinha().contentItem, i => i.tipo !== undefined && i.altura !== undefined && aVista(i)))
            foto("janelinha_" + botao + "_" + d.tag)
            fecharComEsc()
        }
    }
}
"""


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else str(AQUI.parents[1])
    fotos = os.environ.get("RUSTINHO_FOTOS", "")
    if fotos:
        os.makedirs(fotos, exist_ok=True)
    with TemporaryDirectory(prefix="rustinho-023f-") as pasta:
        try:
            os.environ["QML_IMPORT_PATH"] = partida_real.compilar(raiz, pasta)
        except partida_real.Inconclusivo as e:
            print(f"INCONCLUSIVO: {e}")
            return 2
        return bancada.rodar(raiz, CENA.replace("FOTOS", '"' + fotos + '"'), api=API, extras=partida_real.TIPOS,
                             casos=[c if "::" in c else "Faixas023::" + c for c in sys.argv[2:]], tempo=300)


if __name__ == "__main__":
    sys.exit(main())
