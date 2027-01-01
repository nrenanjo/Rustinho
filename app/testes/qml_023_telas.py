#!/usr/bin/env python3
"""023. O que cada tela manda ao abismo: o tipo certo, a frase certa e nada em dobro, com o Main e a tela partida de verdade.

- o que pede uma ação e a recusa do que a pessoa acabou de fazer ficam até o clique; o que só informa passa sozinho;
- o recado de um campo fica embaixo dele, e não vira pílula; o que nenhum campo à vista mostra, vira;
- a falha no Laya e no Corretor sai no abismo; "Falta salvar" sai quando não falta mais;
- quem abre o Fiscal fica sabendo, uma vez por visita, que ele ainda não emite;
- as frases: o número certo de cada coisa, sem cor de um tema só e sem texto feito para o registro;
- o vão que se abre não esconde o campo em que a pessoa escreve, nem o botão da janelinha.

Com RUSTINHO_FOTOS=<pasta>, grava as telas como a pessoa as vê.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_023_telas.py [raiz] [Telas023::caso...]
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

API = laya.API.replace("    function gerentesParaEscolher()", """    function semChave(objeto, chave) { const novo = Object.assign({}, objeto); delete novo[chave]; return novo }
    function comGerenteEscolhido(dados, gerentes, i) { return dados }
    function comandoAtivo() { return "" }
    property var _fontes: ({})
    signal assuntoMudou(string assunto)
    function imprimir(tipo, id, depois) { depois({ok: true, dados: {impresso: false}}) }
    function gerentesParaEscolher()""")
assert "function imprimir(" in API
SISTEMA = bancada.SISTEMA.replace("    function fazendo()", """    function conferir_campo(tipo, texto) { return true }
    function movimento_reduzido_sistema() { return false }
    function fazendo()""")

CENA = abismo.CENA[:abismo.CENA.index("    // ================================================================== Tempo")].replace(
    'name: "Abismo023"', 'name: "Telas023"') + r"""
    // ---- O núcleo de mentira das telas ----
    readonly property var fichaDaPeca: ({id: "p1", tipo: "peca", nome: "Amortecedor dianteiro", codigo: "6625", codigoAviso: "", marca: "", unidade: "PC", codigoBarras: "", codigoOriginal: "",
        categoria: "", ativo: true, verCustos: true, custo: "14,09", precos: [{tabela: 1, nome: "Revenda", preco: "28,18", lucro: "100"}], acompanha: true, estoqueInicial: "", estoqueMinimo: "",
        local: "", ncm: "", cest: "", origem: 0, csosn: "102", monofasico: false, anpCodigo: "", anpDescricao: "", variacao: "", variacoes: [], precoAberto: false, ofertaPreco: "", ofertaAte: "",
        fiscal: {issAliquota: ""}, peso: "", descontoMaximo: "", comissao: "", observacoes: "", aplicacoes: [], equivalentes: [], fornecedores: []})
    readonly property var fichaDaPessoa: ({id: "c1", codigo: "12", papel: "cliente", cliente: true, fornecedor: false, funcionario: false, tipo: "F", documento: "", nome: "Marina Alves", fantasia: "", ie: "",
        indicadorIe: 9, telefone: "", celular: "", email: "", cep: "", logradouro: "", numero: "", complemento: "", bairro: "", municipio: "", uf: "", limiteCredito: "", diaVencimento: "", observacoes: "",
        ativo: true, veiculos: [], historico: []})
    readonly property var ordem: ({id: "o1", situacao: "aprovada", atrasada: false, historico: [], numero: "12", clienteId: "c", cliente: "Ana", telefone: "", placa: "ABC1234", veiculo: "Fiat", km: "",
        defeito: "", diagnostico: "", observacoes: "", previsao: "", descontoTexto: "", mecanicoId: "", acertos: [], calculo: {itens: [], total: "0,00"}})
    function itemDaCompra(i) {
        return {id: "i" + i, indice: i, codigo: "FR-" + i, descricao: "LONA DE FREIO " + i, quantidade: "2", unidade: "JG", valorUnitario: "10,00", total: "20,00", acao: i % 2 ? "" : "existente", produtoId: "p1",
                produto: "Lona de freio", fator: "1", custo: "10,00", precos: [], ncm: "", codigoBarras: "", sugestoes: [], grupo: "", erro: "", novoNome: "", preco: "20,00", lucro: "100", aviso: ""}
    }
    function notaDeCompra(extra) {
        return Object.assign({id: "k1", situacao: "rascunho", numero: "42", fornecedor: "ABC", fornecedorDocumento: "", fornecedorCidade: "", natureza: "", totalProdutos: "", frete: "", ipi: "", icmsSt: "", desconto: "",
            total: "", custoTotal: "", itens: [], duplicatas: [], freteExtra: "", observacoes: "", atualizarPrecos: true, gerarPagar: false, assinaturaTexto: "", autorizacaoTexto: "", autorizacao: "autorizada",
            avisoDestinatario: "", chave: "35260611111111000111550010000000421000000421", pendentes: 0, novas: 0, ignorados: 0, parcelasPagar: 0, podeLancar: true}, extra || {})
    }
    property var caixaDeHoje: null
    function resumoDoCaixa(esperado) {
        return {aberto: true, lojaToda: false, souGaveta: true, gaveta: null, computadores: [], caixaDaLoja: null, historico: [],
                resumo: {sessao: {id: "s1", numero: 3, abertoEm: "29/12/2026 08:00", abertoPor: "Ana", troco: "100,00"}, esperado: esperado, porForma: [], recebidoPorForma: [], movimentos: [],
                         vendas: 0, recebimentos: 0, canceladas: 0, desfeitasFora: 0, devolvido: "0,00", sangrias: "0,00", suprimentos: "0,00", totalRecebido: "0,00", totalVendido: "0,00", valorInicial: "100,00", porUsuario: []}}
    }
    // As respostas de sempre, mais as deste caso.
    function com(extras) {
        limpo()
        fila.prazo = Qt.binding(() => w.telaPartida && pilha().currentItem && pilha().currentItem.objectName === "telaInicio" ? 5000 : 10000)
        Api.respostas = Object.assign({}, Api.respostas, {
            numero_formatar: d => ok({texto: d.texto || ""}), produto_abrir: ok(fichaDaPeca), produto_novo: ok(Object.assign({}, fichaDaPeca, {id: "", nome: "", codigo: ""})),
            pessoa_abrir: ok(fichaDaPessoa), ufs_listar: ok({ufs: ["SP"]}), os_abrir: ok(ordem), os_calcular: ok({itens: [], total: "0,00"}), mecanicos: ok([]),
            contas_loja: ok([]), vendas_listar: ok([]), vales_abertos: ok([]), formas_pagamento: ok([{forma: "dinheiro", nome: "Dinheiro", disponivel: true}]),
            caixa_estado: () => ok(caixaDeHoje), corretor_ler: ok({ligado: true, ptBr: true, enUs: false, aprendidas: [{termo: "cubo", chave: "cubo"}]})
        }, extras || {})
        Api.chamados = []
    }
    function init_do_caso() { caixaDeHoje = resumoDoCaixa("180,00") }

    // ---- O que está no abismo ----
    function tipoDe(frase) { const p = pilulaDe(frase); return p ? p.tipo : "(não está no abismo: " + frases().join(" | ") + ")" }
    // Está no abismo, com o tipo pedido, e continua lá depois do prazo de quem só informa.
    function ficaAteOClique(frase, tipo) {
        aberto()
        compare(tipoDe(frase), tipo)
        fila.prazo = 300
        wait(900)
        verify(pilulaDe(frase), "SUMIU_SOZINHO: " + frase)
        fila.prazo = 10000
    }
    function passaSozinho(frase) {
        aberto()
        verify(pilulaDe(frase), "não está no abismo: " + frases().join(" | "))
        fila.prazo = 300
        tryVerify(() => !pilulaDe(frase), 4000, "NAO_PASSOU: " + frase)
    }
    // Tudo o que está escrito dentro da tela ou da janelinha (o abismo fica fora dela).
    function escrito(raiz) { return todos(raiz || w.contentItem, i => typeof i.text === "string" && i.text !== "" && aVista(i)).map(i => i.text) }
    function janelinha() { const l = Array.from(ServicosDaTela.janelinhasAbertas || []); return l.length ? l[l.length - 1] : null }
    function acharPainel(raiz, titulo) {
        const vistos = [], porVer = [raiz]
        while (porVer.length) {
            const o = porVer.pop()
            if (!o || typeof o !== "object" || vistos.includes(o)) continue
            vistos.push(o)
            if (typeof o.titulo === "string" && o.titulo.startsWith(titulo) && o.alturaMaxima !== undefined) return o
            for (const nome of ["contentData", "data", "children", "resources"])
                if (o[nome] !== undefined && o[nome] !== null && o[nome].length !== undefined)
                    for (const f of Array.from(o[nome])) porVer.push(f)
            for (const nome of ["contentItem", "item", "currentItem"])
                if (o[nome]) porVer.push(o[nome])
        }
        return null
    }

    // ================================================================== O que pede ação fica
    function test_restaurado_pede_para_reabrir() {
        init_do_caso()
        // Só há reabrir no modo seguro. O núcleo mantém o bloqueio depois de encerrar a sessão.
        com({backup_restaurar: ok({reabrir: true, conferido: true}),
             usuarios_entrada: ok([{id: "u1", nome: "Teste", gerente: true}]),
             permissao: () => ok({pode: !!w.estado.usuario?.gerente}),
             estado: () => ok(Object.assign({}, w.estado, {usuario: null, modoSeguro: true}))})
        w.estado = Object.assign({}, w.estado, {modoSeguro: true})
        ir("TelaConfiguracoes")
        tela.verBackup = true
        tela.secao = "backup"
        let secao = null
        tryVerify(() => { secao = todos(tela, i => i.restaurar !== undefined && i.restaurando !== undefined)[0]; return !!secao && aVista(secao) }, 3000)
        const copia = {nome: "x", caminho: "x", quando: "ontem", nuvem: false}
        fila.esvaziar()
        secao.pedirSenhaDe = copia
        secao.restaurar(copia, "teste")
        try {
            tryVerify(() => String(pilha().currentItem).includes("TelaEntrar"), 5000)
            aberto()
            const aviso = "O backup foi restaurado. Feche e abra o Rustinho para voltar a usar este caixa."
            compare(partida.presas().map(p => p.texto), [aviso])
            compare(partida.presas()[0].botao, "Fechar o Rustinho")
            compare(fila.total, 0)
            fila.prazo = 300
            clicarOndeVe(partida.presas()[0], 40)
            wait(900)
            compare(partida.presas().map(p => p.texto), [aviso])
        } finally {
            fila.prazo = 10000
            if (w.backupRestaurado) w.backupRestaurado = false
            w.estado = Object.assign({}, w.estado, {modoSeguro: false})
        }
    }
    function test_etiquetas_que_pedem_para_conferir() {
        init_do_caso()
        const previa = {produtoId: "p1", nome: "Lona de freio", codigo: "1", preco: "10,00", barras: "", oferta: null, bloqueio: ""}
        let resposta = {ok: false, campo: "", erro: "Prova"}
        com({etiqueta_previa: ok(previa), etiquetas_opcoes: ok({modelo: "", barras: true, loja: true, ajusteX: 0, ajusteY: 0, modelos: []}), trabalho_gerente_concluir: () => resposta})
        ir("TelaEtiquetas", {rascunhoRecuperado: {resumo: {id: "r1", atualizadoTexto: "ontem"}, estado: {itens: [{produtoId: "p1", quantidade: 2}], impressaoPendente: true}}})
        ficaAteOClique("Ao anotar esta lista, a impressão ainda estava em andamento. Antes de repetir, confira a fila da impressora.", "acao")
        for (const [campo, frase] of [["", "Enviado para a impressora. A lista continua nos Rascunhos. Use “Concluir rascunho” para tentar de novo sem imprimir."],
                                      ["resumoEsperado", "A lista foi impressa, mas o rascunho mudou. Confira a nova versão em Rascunhos."]]) {
            fila.esvaziar()
            resposta = {ok: false, campo: campo, erro: "Prova"}
            tela.trabalhoDesativadoId = "x1"
            tela.concluirListaDoDesativado()
            ficaAteOClique(frase, "acao")
        }
        tela.trabalhoDesativadoId = ""
    }

    // ================================================================== A recusa do que a pessoa fez fica
    function test_peca_nova_com_o_preco_mudado() {
        init_do_caso()
        com({})
        ir("TelaPeca")
        todos(tela, i => i.rotulo === "Nome da peça" && i.focar)[0].texto = "Lona de freio"
        Api.respostas = Object.assign({}, Api.respostas, {produto_novo: ok(Object.assign({}, fichaDaPeca, {id: "", nome: "", codigo: "", precos: [{tabela: 1, nome: "Revenda", preco: "99,00", lucro: "250"}]}))})
        tela.salvar()
        verify(!Api.chamados.some(c => c.cmd === "produto_salvar"), "salvou sem a pessoa conferir")
        ficaAteOClique("Os preços mudaram enquanto a ficha estava aberta. Confira e salve de novo.", "erro")
        fila.esvaziar()
        // O gerente saiu com a ficha aberta: quem está agora não vê custos, e a ficha não pôde ser relida.
        Api.respostas = Object.assign({}, Api.respostas, {permissao: d => ok({pode: d.acao !== "custos_ficha"}), produto_novo: {ok: false, erro: "Prova"}})
        tela.salvar()
        ficaAteOClique("A permissão da ficha mudou. Peça ao gerente para liberar a edição ou anote para continuar depois.", "erro")
    }
    function test_tabelas_mudadas_em_outro_caixa() {
        init_do_caso()
        com({})
        n.config.verLucro = true
        ir("TelaConfiguracoes")
        const outra = JSON.parse(JSON.stringify(n.config))
        outra.verLucro = true
        outra.tabelas[0].lucroPadrao = "80"
        Api.respostas = Object.assign({}, Api.respostas, {config_ler: ok(outra)})
        verify(tela.trazerLucrosDeAgora(), "não viu a mudança")
        ficaAteOClique("As tabelas de preço mudaram em outro caixa. Confira e salve de novo.", "erro")
    }
    function test_receber_sem_a_situacao_do_caixa() {
        init_do_caso()
        com({caixa_estado: {ok: false, erro: "Prova"}, venda_calcular: ok({itens: [], total: "0,00", falta: "0,00", troco: "0,00"})})
        ir("TelaVender")
        tela.carrinho = [{produtoId: "a", quantidade: "1", preco: "", desconto: ""}]
        tela.abrirReceber()
        ficaAteOClique("Não deu para conferir o caixa agora. Tente de novo em instantes.", "erro")
        tela.carrinho = []
    }
    function test_trocar_de_cliente_no_rascunho_de_outro() {
        init_do_caso()
        com({})
        ir("TelaReceber")
        tela.trabalhoDesativadoId = "x1"
        tela.abrirCliente("c9")
        ficaAteOClique("Volte aos Rascunhos antes de trocar de cliente.", "erro")
        tela.trabalhoDesativadoId = ""
    }
    function test_contagem_que_nao_foi_guardada() {
        init_do_caso()
        com({trabalho_guardar: {ok: false, erro: "O disco está cheio."}})
        ir("TelaCaixa")
        const j = acharPainel(tela, "Fechar o caixa")
        j.abrirCom()
        tryVerify(() => j.opened)
        todos(j.contentItem, i => i.rotulo === "Dinheiro contado" && i.focar)[0].texto = "150,00"
        wait(50)
        j.close()
        ficaAteOClique("Não foi possível guardar a contagem. Abra “Fechar caixa” para conferir o que você digitou.", "erro")
    }
    // "Falta salvar" pede o Salvar: fica. Salvo o resto, não vale mais, e sai sem ninguém clicar.
    function test_falta_salvar() {
        init_do_caso()
        com({})
        ir("TelaConfiguracoes")
        verify(tela.completo)
        const loja = todos(tela, i => i.rotulo === "Nome da loja" && i.focar)[0]
        verify(loja, "não achei o nome da loja")
        const de = loja.texto
        loja.texto = "Outra loja"
        loja.editado()
        tela.conferirAlteracao()
        verify(tela.alterado)
        tela.dizerOQueFalta(tela.secoesMudadas())
        ficaAteOClique("Falta salvar: Loja. Confira e toque em Salvar (F2).", "acao")
        loja.texto = de
        tela.conferirAlteracao()
        verify(!tela.alterado)
        tryVerify(() => fila.total === 0, 1000, "CONTINUA_DIZENDO_QUE_FALTA")
        // Descartado ao sair, também não.
        loja.texto = "Outra loja"
        tela.conferirAlteracao()
        tela.dizerOQueFalta(tela.secoesMudadas())
        aberto()
        w.trocarPara("TelaInicio", {})
        tryVerify(() => !pilulaDe("Falta salvar: Loja. Confira e toque em Salvar (F2)."), 2000, "FICOU_DEPOIS_DE_SAIR")
    }

    function test_retirar_barras_na_ficha_e_retomar_o_rascunho() {
        init_do_caso()
        const peca = Object.assign({}, fichaDaPeca, {codigoBarras: "ANTES", gtins: [
            {gtin: "ANTES", tipo: "comercial", origem: "manual"},
            {gtin: "EXTRA", tipo: "comercial", origem: "cBarra"},
            {gtin: "EXTRA", tipo: "tributavel", origem: "cBarraTrib"}]})
        let pedido
        com({produto_abrir: ok(peca), produto_salvar: d => {
            pedido = d
            return {ok: false, campo: "codigoBarras", erro: "Confira o código de barras."}
        }})
        ir("TelaPeca", {produtoId: "p1"})
        const opcoes = () => todos(tela, i => i.objectName === "retirarBarras" && i.visible)
        compare(opcoes().length, 1, "uma escolha para o código extra, mesmo em duas linhas da nota")
        const extra = opcoes()[0]
        verify(extra.text.includes("EXTRA"))
        mouseClick(extra, 12, extra.height / 2)
        tela.conferirAlteracao()
        verify(tela.alterado)
        compare(tela.coletar().retirarBarras, ["EXTRA"])
        const principal = findChild(tela, "campoCodigoBarras")
        principal.texto = "DEPOIS"
        const retrato = JSON.parse(JSON.stringify(tela.coletarRetrato()))
        mouseClick(extra, 12, extra.height / 2)
        compare(tela.coletar().retirarBarras, [])
        tela.restaurarRetrato(retrato)
        verify(opcoes()[0].checked)
        tela.salvar()
        tryVerify(() => !!pedido)
        compare(pedido.codigoBarrasAntes, "ANTES")
        compare(pedido.codigoBarras, "DEPOIS")
        compare(pedido.retirarBarras, ["EXTRA"])
        compare(principal.texto, "DEPOIS")
        verify(opcoes()[0].checked)
    }

    function test_retirar_barras_escolhe_so_o_codigo_errado() {
        init_do_caso()
        const extras = ["CAIXA-1", "CAIXA-2"].map(c => ({gtin: c, tipo: "comercial", origem: "cBarra"}))
        com({produto_abrir: ok(Object.assign({}, fichaDaPeca, {gtins: extras}))})
        ir("TelaPeca", {produtoId: "p1"})
        const trocar = c => {
            parado()
            tryVerify(() => !w.descartandoClique && !w.conferindoLinhaDoToque && !w.movimentoAtivo)
            const aba = todos(tela, i => i.text === c && i.visible)[0]
            verify(!!aba, "Não há como escolher " + c)
            clicarOndeVe(aba, aba.width / 2, aba.height / 2)
            tryVerify(() => marca.text.includes(c), 2000, "A escolha não chegou ao campo de " + c)
        }
        const marca = findChild(tela, "retirarBarras")
        trocar("CAIXA-2")
        verify(marca.text.includes("CAIXA-2"))
        parado()
        clicarOndeVe(marca, 12, marca.height / 2)
        tryCompare(marca, "checked", true)
        trocar("CAIXA-1")
        verify(marca.text.includes("CAIXA-1"))
        verify(!marca.checked)
        compare(tela.coletar().retirarBarras, ["CAIXA-2"])
        foto("retirar_barras")
        trocar("CAIXA-2")
        verify(marca.text.includes("CAIXA-2"))
        verify(marca.checked)
    }

    // ================================================================== O recado do campo fica no campo
    function test_o_recado_do_campo_nao_vira_pilula() {
        init_do_caso()
        const repetido = "Este código de barras já está cadastrado em outra peça.", disco = "O disco está cheio. Libere espaço e tente de novo."
        let recusa = {ok: false, campo: "codigoBarras", erro: repetido}
        com({produto_salvar: () => recusa, pessoa_salvar: () => recusa})
        ir("TelaPeca", {produtoId: "p1"})
        tela.salvar()
        tryVerify(() => escrito(tela).includes(repetido), 2000, "o campo não diz o que houve")
        compare(fila.total, 0, "O_CAMPO_TAMBEM_VIROU_PILULA")
        // Sem campo, ou num campo que este tipo de peça não mostra: no abismo, até o clique.
        recusa = {ok: false, campo: "", erro: disco}
        tela.salvar()
        ficaAteOClique(disco, "erro")
        fila.esvaziar()
        recusa = {ok: false, campo: "fiscal.issAliquota", erro: "A alíquota do ISS passa de 5%."}
        tela.salvar()
        ficaAteOClique("A alíquota do ISS passa de 5%.", "erro")

        recusa = {ok: false, campo: "documento", erro: "Este documento já está cadastrado em “João”."}
        com({pessoa_salvar: () => recusa})
        ir("TelaPessoa", {pessoaId: "c1"})
        tela.salvar()
        tryVerify(() => escrito(tela).includes(recusa.erro), 2000, "o campo não diz o que houve")
        compare(fila.total, 0, "O_CAMPO_TAMBEM_VIROU_PILULA")
        recusa = {ok: false, campo: "", erro: disco}
        tela.salvar()
        ficaAteOClique(disco, "erro")
    }
    // O vale que sumiu é dito dentro do Receber, junto do pagamento a refazer; não de novo no abismo.
    function test_vale_que_sumiu_so_no_receber() {
        init_do_caso()
        com({venda_calcular: ok({itens: [], total: "50,00", falta: "20,00", troco: "0,00", pagamentos: []})})
        ir("TelaVender")
        const j = acharPainel(tela, "Receber R$")
        j.abrirCom("50,00", {total: "50,00", formas: [], vale: {valor: "20,00", valeId: "v9"}, parcelas: "1", primeiroVencimento: "", cheques: null})
        tryVerify(() => j.opened)
        const frase = "O vale-troca guardado não está mais disponível. Escolha outra forma para o valor de R$ 20,00."
        tryVerify(() => escrito(j.contentItem).includes(frase), 2000, "o Receber não diz: " + escrito(j.contentItem))
        compare(frases().filter(f => f === frase), [], "DITO_DUAS_VEZES")
    }

    // ================================================================== Laya, Corretor e Fiscal
    function test_laya_e_corretor_que_nao_salvaram() {
        init_do_caso()
        const erro = "O disco está cheio. Libere espaço e tente de novo."
        let salvar = {ok: false, erro: erro}
        com({laya_salvar: () => salvar, corretor_salvar: () => salvar, corretor_esquecer: () => salvar})
        ir("TelaConfiguracoes", {secao: "laya"})
        const caixinha = item("laya_buscas")
        const era = caixinha.checked
        mouseClick(caixinha, 12, caixinha.height / 2)
        ficaAteOClique(erro, "erro")
        compare(caixinha.checked, era, "a caixa volta ao que vale")
        verify(!escrito(tela).includes(erro), "ESCRITO_TAMBEM_NA_TELA")
        fila.esvaziar()
        fechado()
        tela.escolherSecao("corretor")
        tryVerify(() => item("preferencia_ptBr"), 2000)
        compare(texto("escolhaDoCorretor"), "A escolha é sua e fica salva na hora.")
        const pt = item("preferencia_ptBr")
        mouseClick(pt, 12, pt.height / 2)
        ficaAteOClique(erro, "erro")
        compare(pt.checked, true)
        compare(texto("escolhaDoCorretor"), "A escolha é sua e fica salva na hora.")
        fila.esvaziar()
        todos(tela, i => i.objectName === "esquecer0")[0].clicked()
        ficaAteOClique(erro, "erro")
        fila.esvaziar()
        fechado()
        // O que o núcleo ajustou sozinho só informa.
        salvar = ok({ligado: false, ptBr: false, enUs: false, aviso: "Sem nenhum idioma, o corretor ficou desligado."})
        mouseClick(pt, 12, pt.height / 2)
        passaSozinho("Sem nenhum idioma, o corretor ficou desligado.")
        // Não deu nem para ler: a parte diz por que está apagada, também depois de o aviso sair.
        fila.esvaziar()
        Api.respostas = Object.assign({}, Api.respostas, {corretor_ler: {ok: false, erro: erro}, laya_ler: {ok: false, erro: erro}})
        for (const [parte, nome] of [["laya", "quantoOLayaAprendeu"], ["corretor", "escolhaDoCorretor"]]) {
            tela.escolherSecao("sobre")
            tela.escolherSecao(parte)
            tryVerify(() => pilulaDe(erro), 2000)
            verify(texto(nome).includes("não abriram. Volte a esta parte daqui a pouco."), texto(nome))
            fila.esvaziar()
        }
    }
    function test_fiscal_avisa_uma_vez_por_visita() {
        init_do_caso()
        const frase = "A emissão pelo Rustinho ainda não está disponível."
        com({})
        ir("TelaConfiguracoes")
        verify(!pilulaDe(frase), "avisou antes de abrir o Fiscal")
        tela.escolherSecao("fiscal")
        compare(tela.secao, "fiscal")
        aberto()
        compare(tipoDe(frase), "info")
        foto("fiscal")
        fila.esvaziar()
        for (const s of ["sobre", "fiscal"]) tela.escolherSecao(s)
        wait(100)
        verify(!pilulaDe(frase), "REPETIU_NA_MESMA_VISITA")
        // Outra visita, já aberta no Fiscal.
        ir("TelaConfiguracoes", {secao: "fiscal"})
        compare(tela.secao, "fiscal")
        aberto()
        compare(tipoDe(frase), "info")
        fila.esvaziar()
        // Quem não é gerente e desiste da senha não vê o Fiscal, nem o aviso.
        w.estado = {usuario: {id: "u2", nome: "Bia", papel: "caixa", gerente: false}, loja: "Loja", caixa: "Caixa 1", validadeOrcamento: 7}
        ir("TelaConfiguracoes", {semGerente: true})
        tela.escolherSecao("fiscal")
        wait(100)
        verify(!pilulaDe(frase), "AVISOU_QUEM_NAO_ABRIU")
    }

    // ================================================================== As frases
    function test_troca_de_dados_parada() {
        init_do_caso()
        const parado = {tarefasComFalha: [{tarefa: "receber", motivo: "erro interno", situacao: "parada"}], ligado: true}
        com({sync_salvar: () => ok(Object.assign({}, n.sync, parado)), sync_tentar_novamente: () => ok(Object.assign({}, n.sync, parado))})
        ir("TelaConfiguracoes")
        tela.verSimultaneidade = true
        tela.secao = "caixas"
        const ligado = todos(tela, i => i.checked !== undefined && aVista(i) && String(i.text).startsWith("Trocar"))[0] || todos(tela, i => i.checked !== undefined && aVista(i))[0]
        ligado.checked = true
        const frase = "A troca de dados não está funcionando. Veja em Simultaneidade › Caixas e toque em “Tentar de novo”."
        for (const fazer of [() => tela.salvarSync(), () => tela.tentarSyncNovamente()]) {
            fila.esvaziar()
            fazer()
            aberto()
            compare(frases().filter(f => f.includes("erro interno")), [], "TEXTO_DO_REGISTRO")
            compare(tipoDe(frase), "erro")
        }
        // O motivo continua no quadro, com o botão.
        verify(escrito(tela).some(x => x.includes("erro interno")), "o quadro perdeu o motivo")
        verify(escrito(tela).includes("Tentar de novo"))
    }
    function test_compra_lancada_data() {
        return [{tag: "um de cada", r: [1, 1, 1, 1], frase: "Compra lançada: 1 item no estoque, 1 peça nova, 1 preço atualizado, 1 parcela no A pagar."},
                {tag: "dois de cada", r: [2, 2, 2, 2], frase: "Compra lançada: 2 itens no estoque, 2 peças novas, 2 preços atualizados, 2 parcelas no A pagar."},
                {tag: "só o estoque", r: [0, 0, 0, 0], frase: "Compra lançada: nenhum item no estoque."}]
    }
    function test_compra_lancada(d) {
        init_do_caso()
        const [estoque, novas, precos, parcelas] = d.r
        com({compra_abrir: ok(notaDeCompra()), compra_lancar: ok({compra: notaDeCompra({situacao: "lancada"}), resumo: {itensEstoque: estoque, pecasNovas: novas, precosAtualizados: precos, parcelasPagar: parcelas}})})
        ir("TelaCompra", {compraId: "k1"})
        tela.lancar()
        // Lançar no estoque pede a confirmação.
        const b = () => janelinha() && todos(janelinha().contentItem, i => ["Lançar no estoque", "Lançar sem peças"].includes(i.text) && i.clicked && aVista(i))[0]
        tryVerify(() => !!b(), 2000, "não perguntou: " + frases())
        b().clicked()
        aberto()
        compare(frases(), [d.frase])
    }
    // Todos os itens ficaram de fora (a nota de entrega futura): nem a pergunta nem o botão falam em "0 itens".
    function test_compra_sem_nenhum_item() {
        init_do_caso()
        const nota = notaDeCompra()
        com({compra_abrir: ok(Object.assign({}, nota, {ignorados: nota.itens.length}))})
        ir("TelaCompra", {compraId: "k1"})
        tela.lancar()
        tryVerify(() => janelinha() && janelinha().opened, 2000, "não perguntou: " + frases())
        const l = escrito(janelinha().contentItem)
        verify(l.some(t => t.startsWith("nenhum item entra no estoque") || t.includes("nenhum item entra no estoque")), "FRASE: " + l)
        verify(!l.some(t => /\b0 ite(m|ns)/.test(t)), "FRASE: " + l)
        verify(l.includes("Lançar sem peças") && !l.includes("Lançar no estoque"), "BOTAO: " + l)
    }
    function test_rev4_estorno_sem_pecas_e_sem_contas() {
        init_do_caso()
        const nota = notaDeCompra({situacao: "lancada", entraNoEstoque: false, parcelasEstorno: 0})
        com({compra_abrir: ok(nota)})
        ir("TelaCompra", {compraId: "k1"})
        tela.estornar()
        tryVerify(() => janelinha() && janelinha().opened, 2000)
        verify(escrito(janelinha().contentItem).some(t => t.includes("sem alterar o estoque ou o A pagar")))
        janelinha().close()
        com({compra_abrir: ok(Object.assign({}, nota, {situacao: "estornada"}))})
        ir("TelaInicio")
        ir("TelaCompra", {compraId: "k1"})
        verify(escrito(tela).some(t => t.includes("Nada mudou no estoque nem no A pagar.")))
    }
    // O estorno diz antes o que conferir: a nota lançada em dois caixas, a remessa que ficou sem as peças por causa desta.
    function test_estorno_diz_o_que_conferir_data() {
        const a = "Esta nota foi lançada em dois caixas: o estorno tira as peças dos dois."
        return [{tag: "com peças", entra: true, aviso: a}, {tag: "sem peças", entra: false, aviso: a}, {tag: "sem aviso", entra: true, aviso: ""}]
    }
    function test_estorno_diz_o_que_conferir(d) {
        init_do_caso()
        const lancada = notaDeCompra({situacao: "lancada", entraNoEstoque: d.entra, avisoEstorno: d.aviso})
        com({compra_abrir: ok(lancada)})
        ir("TelaCompra", {compraId: "k1"})
        compare(todos(tela, i => i.text === "Etiquetas" && i.clicked && aVista(i)).length, d.entra ? 1 : 0, "ETIQUETAS_SEM_PECA")
        tela.estornar()
        tryVerify(() => janelinha() && janelinha().opened, 2000)
        const l = escrito(janelinha().contentItem)
        compare(l.includes(d.aviso), d.aviso !== "", "AVISO: " + l)
        compare(l.some(t => t.startsWith("As peças desta nota saem do estoque.")), d.entra, "FRASE: " + l)
        compare(l.includes("Esta compra não pôs peças no estoque: saem só as contas a pagar dela."), !d.entra, "FRASE: " + l)
        janelinha().close()
        // Estornada, a tela continua dizendo.
        com({compra_abrir: ok(Object.assign({}, lancada, {situacao: "estornada"}))})
        ir("TelaInicio")
        ir("TelaCompra", {compraId: "k1"})
        compare(escrito(tela).some(t => d.aviso !== "" && t.includes(d.aviso)), d.aviso !== "", "O_AVISO_SUMIU_DEPOIS")
    }
    function test_caixa_fechado_data() {
        const l = [[0, "0,00", "O dinheiro bateu."], [-100, "-1,00", "Faltou R$ 1,00 na gaveta."], [-199, "-1,99", "Faltou R$ 1,99 na gaveta."], [-200, "-2,00", "Faltaram R$ 2,00 na gaveta."],
                   [-50, "-0,50", "Faltaram R$ 0,50 na gaveta."], [-1, "-0,01", "Faltou R$ 0,01 na gaveta."], [150, "1,50", "Sobrou R$ 1,50 na gaveta."], [50, "0,50", "Sobraram R$ 0,50 na gaveta."]]
        return l.map(([c, v, f]) => ({tag: v, centavos: c, valor: v, frase: "Caixa fechado. " + f}))
    }
    function test_caixa_fechado(d) {
        init_do_caso()
        com({caixa_fechar: ok({sessao: {id: "s1"}, diferencaCentavos: d.centavos, diferenca: d.valor})})
        ir("TelaCaixa")
        const j = acharPainel(tela, "Fechar o caixa")
        j.abrirCom()
        tryVerify(() => j.opened)
        j.efetivar()
        aberto()
        verify(frases().includes(d.frase), "FRASE: " + frases())
    }
    function test_pendencias_aplicadas() {
        init_do_caso()
        let quantas = 1
        com({pendencias_reaplicar: () => ok({aplicadas: quantas, pendencias: []})})
        ir("TelaConfiguracoes")
        for (const [q, frase] of [[1, "1 pendência aplicada."], [3, "3 pendências aplicadas."], [0, "Nenhuma pendência pôde ser aplicada ainda."]]) {
            quantas = q
            tela.reaplicarPendencias()
            verify(frases().includes(frase), "FRASE: " + frases())
        }
    }
    function test_o_item_a_corrigir_sem_o_nome_da_cor() {
        init_do_caso()
        com({venda_calcular: ok({itens: [{descricao: "Lona", erro: "Sem estoque.", quantidade: "1", preco: "1,00", total: "1,00"}], total: "1,00", falta: "0,00", troco: "0,00"})})
        caixaDeHoje = Object.assign({}, caixaDeHoje, {aberto: true})
        ir("TelaVender")
        tela.carrinho = [{produtoId: "a", quantidade: "1", preco: "", desconto: ""}]
        tela.abrirReceber()
        aberto()
        compare(tipoDe("Corrija o item destacado no carrinho."), "erro")
        tela.carrinho = []
        for (const [quantos, frase] of [[1, "Decida o que fazer com o item destacado."], [3, "Decida o que fazer com os 3 itens destacados."]]) {
            com({compra_abrir: ok(notaDeCompra({pendentes: quantos}))})
            ir("TelaCompra", {compraId: "k1"})
            tela.lancar()
            aberto()
            compare(tipoDe(frase), "erro")
        }
    }
    function test_a_ordem_diz_o_que_voltou() {
        init_do_caso()
        com({os_situacao: ok(Object.assign({}, ordem, {situacao: "orcamento"}))})
        ir("TelaOrdem", {osId: "o1"})
        const b = todos(tela, i => i.text === "Voltar etapa" && i.clicked && aVista(i))[0]
        verify(b, "não achei o Voltar etapa")
        b.clicked()
        const sim = () => janelinha() && todos(janelinha().contentItem, i => i.clicked && i.tipo !== undefined && aVista(i)).pop()
        if (janelinha()) sim().clicked()
        aberto()
        compare(frases(), ["A ordem voltou para orçamento."])
    }
    function test_peca_apagada_sai_do_carrinho() {
        init_do_caso()
        com({venda_calcular: ok({itens: [{descricao: "Lona de freio", apagada: true, erro: "", quantidade: "1", preco: "1,00", total: "1,00"}], total: "1,00", falta: "0,00", troco: "0,00"})})
        ir("TelaVender")
        tela.carrinho = [{produtoId: "a", quantidade: "1", preco: "", desconto: ""}]
        tela.recalcular()
        tela.tirarApagadas()
        passaSozinho("A peça “Lona de freio” foi apagada e saiu do carrinho.")
    }

    // ================================================================== O vão e quem está escrevendo
    function tresErros() { for (const t of ["Primeiro erro.", "Segundo erro.", "Terceiro erro."]) w.avisar(t, "erro"); aberto(); wait(80) }
    // O campo inteiro dentro da rolagem, e acima do corte ou abaixo do vão: a pessoa o vê.
    function campoAVista(campo, rolagem) {
        const y = campo.mapToItem(rolagem, 0, 0).y
        return y >= -0.5 && y + campo.height <= rolagem.height + 0.5
    }
    function rolagemDe(item) { let p = item.parent; while (p && !(p.contentY !== undefined && p.contentHeight > p.height)) p = p.parent; return p }
    // `onde`: a rolagem da tela (o objectName), quando ela tem mais de uma.
    function test_o_campo_em_uso_continua_a_vista_data() {
        return [{tag: "peça", tela: "TelaPeca", props: {produtoId: "p1"}}, {tag: "pessoa", tela: "TelaPessoa", props: {pessoaId: "c1"}},
                {tag: "carrinho", tela: "TelaVender", props: {}, onde: "listaDoCarrinho"}, {tag: "compra", tela: "TelaCompra", props: {compraId: "k1"}},
                {tag: "configurações", tela: "TelaConfiguracoes", props: {secao: "loja"}},
                {tag: "carro da ordem", tela: "TelaOrdem", props: {osId: "o1"}, onde: "rolagemDoCarro"},
                {tag: "itens da ordem", tela: "TelaOrdem", props: {osId: "o1", parte:"pecas"}, onde: "rolagemDaOrdem"},
                {tag: "etiquetas", tela: "TelaEtiquetas", props: {rascunhoRecuperado: {resumo: {id: "r1", atualizadoTexto: "ontem"},
                    estado: {itens: Array.from({length: 30}, (_, i) => ({produtoId: "p" + i, quantidade: 2}))}}}, onde: "listaDeEtiquetas"},
                {tag: "devolução", tela: "TelaDevolucao", props: {vendaId: "v1"}, onde: "listaDaDevolucao"}]
    }
    function test_o_campo_em_uso_continua_a_vista(d) {
        init_do_caso()
        const trinta = Array.from({length: 30}, (_, i) => i)
        const daOrdem = trinta.map(i => ({tipo: "peca", produtoId: "a" + i, codigo: "01" + i, descricao: "Lona de freio " + i, quantidade: "1", unidade: "UN", preco: "10,00", desconto: "", total: "10,00", erro: "", estoque: "9"}))
        com({compra_abrir: ok(notaDeCompra({itens: trinta.map(itemDaCompra)})), os_abrir: ok(Object.assign({}, ordem, {calculo: {itens: daOrdem, total: "300,00"}})), os_calcular: ok({itens: daOrdem, total: "300,00"}),
             etiqueta_previa: e => ok({produtoId: e.produtoId, nome: "Lona de freio", codigo: "1", preco: "10,00", barras: "", oferta: null, bloqueio: ""}),
             etiquetas_opcoes: ok({modelo: "", barras: true, loja: true, ajusteX: 0, ajusteY: 0, modelos: []}),
             devolucao_venda: ok({id: "v1", numero: 7, cliente: "", itens: trinta.map(i => ({vendaItemId: "i" + i, codigo: "01" + i, descricao: "Lona de freio " + i, unidade: "UN", vendido: "2", devolvido: "0", encomendado: "0",
                                                                                              entregue: "0", pode: "2", valorUnitario: "10,00"}))}),
             venda_calcular: e => ok({itens: e.itens.map((x, i) => ({codigo: "01" + i, descricao: "Lona de freio " + i, marca: "", unidade: "UN", quantidade: "1", preco: "10,00", precoTabela: "10,00", desconto: "",
                                                                        total: "10,00", erro: "", estoque: "9", avisoEstoque: ""})), total: "300,00", falta: "300,00", troco: "0,00", quantidadeItens: "30", subtotal: "300,00", desconto: "0,00"})})
        if (d.tela === "TelaPeca")
            abrirFichaLonga()
        else
            ir(d.tela, d.props)
        // As duas abas cabem inteiras na janela larga. Em pé há rolagem de
        // verdade, inclusive no editor que substituiu os campos nas linhas.
        if (d.tela === "TelaOrdem") tamanho(400, 720)
        if (d.tag === "itens da ordem") tela.abrirItem(0)
        // Em duas colunas o cadastro pode caber inteiro. Em uma, a rolagem é necessária.
        if (d.tag === "pessoa")
            tamanho(400, 800)
        if (d.tag === "compra")
            tela.abrirItem(2)  // A primeira pendência ainda não tem campo de quantidade.
        if (d.tag === "carrinho") {
            tela.carrinho = trinta.map(i => ({produtoId: "a" + i, quantidade: "1", preco: "", desconto: ""}))
            tela.recalcular()
        }
        wait(100)
        // O campo da principal rolagem da tela que fica no pé dela, com a página rolada até ali.
        const campos = todos(tela, i => i.cursorRectangle !== undefined && i.readOnly === false && i.enabled && aVista(i) && rolagemDe(i)
                                        && (!d.onde || rolagemDe(i).objectName === d.onde))
        verify(campos.length > 0, "não achei campo na rolagem")
        const rolagem = rolagemDe(campos[0]), pe = i => i.mapToItem(rolagem, 0, i.height).y
        const daqui = campos.filter(i => rolagemDe(i) === rolagem).sort((a, b) => pe(a) - pe(b))
        const campo = daqui.find(i => pe(i) > rolagem.height - 60) || daqui[daqui.length - 1]
        rolagem.contentY += Math.max(0, pe(campo) - rolagem.height + 4)
        wait(60)
        campo.forceActiveFocus(Qt.MouseFocusReason)
        verify(campo.activeFocus)
        wait(60)
        verify(campoAVista(campo, rolagem))
        const antes = rolagem.height
        tresErros()
        verify(rolagem.height < antes - 100, "o vão não encolheu a rolagem: " + antes + " → " + rolagem.height)
        verify(campo.activeFocus, "perdeu o cursor")
        tryVerify(() => campoAVista(campo, rolagem), 1500, "O_CAMPO_SAIU_DA_VISTA")
        // Com o título e o erro dele, quando ele tem.
        const inteiro = campoDaEntrada(campo)
        tryVerify(() => campoAVista(inteiro, rolagem), 1500, "O_TITULO_OU_O_ERRO_SAIU_DA_VISTA")
        foto("campo_" + d.tag.replace(/ /g, "_"))
    }
    function campoDaEntrada(entrada) { let p = entrada.parent; while (p && p.entrada !== entrada) p = p.parent; return p || entrada }
    // A tela está a caminho de outro lugar e o aviso chega junto: ela vai até lá, e não para no campo do cursor.
    function abrirFichaLonga() {
        // Na ficha dividida em vistas, são os códigos nos fornecedores, no cartão Peça, que podem ocupar várias alturas de janela.
        const fornecedores = Array.from({length:40}, (_,i) => ({fornecedorId:"f"+i, fornecedor:"Loja "+i, codigo:"P"+i, fator:"1"}))
        com({produto_abrir: ok(Object.assign({}, fichaDaPeca, {fornecedores:fornecedores}))})
        ir("TelaPeca", {produtoId: "p1"})
        assentar(tela, 100)
    }
    function test_o_vao_nao_para_a_rolagem_no_meio() {
        init_do_caso()
        abrirFichaLonga()
        tamanho(1366, 600)
        const campos = todos(tela, i => i.cursorRectangle !== undefined && i.readOnly === false && i.enabled && aVista(i) && rolagemDe(i))
        const rolagem = rolagemDe(campos[0]), pe = i => i.mapToItem(rolagem, 0, i.height).y
        const perto = campos.filter(i => campoAVista(i, rolagem)).sort((a, b) => pe(b) - pe(a))[0]
        // Longe do cursor, e longe do fim da ficha: até ele, a rolagem não para no limite.
        const longe = campos.filter(i => pe(i) > rolagem.height + 200 && pe(i) < rolagem.contentHeight - rolagem.height).sort((a, b) => pe(b) - pe(a))[0]
        perto.forceActiveFocus(Qt.MouseFocusReason)
        wait(60)
        verify(longe && !campoAVista(longe, rolagem), "a prova precisa do campo longe")
        w.rolarAteItem(rolagem, campoDaEntrada(longe), 24)
        tresErros()
        tryVerify(() => !w.movimentoAtivo, 2000)
        verify(campoAVista(campoDaEntrada(longe), rolagem), "PAROU_NO_MEIO")
    }
    // Quem rolou para ler outra parte não é puxado de volta para o campo em que estava.
    function test_o_vao_nao_puxa_quem_rolou_para_ler() {
        init_do_caso()
        abrirFichaLonga()
        const campo = todos(tela, i => i.cursorRectangle !== undefined && i.readOnly === false && i.enabled && aVista(i) && rolagemDe(i))[0], rolagem = rolagemDe(campo)
        campo.forceActiveFocus(Qt.MouseFocusReason)
        wait(60)
        rolagem.contentY = rolagem.originY + rolagem.contentHeight - rolagem.height
        verify(!campoAVista(campo, rolagem), "a ficha não rolou o bastante para a prova")
        const lendo = rolagem.contentY
        tresErros()
        wait(200)
        verify(campo.activeFocus)
        compare(rolagem.contentY, lendo, "PUXOU_QUEM_LIA")
    }

    // ================================================================== A janelinha e o vão
    function test_o_botao_da_janelinha_continua_a_vista_data() {
        const l = []
        for (const altura of [690, 480])
            l.push({tag: "Ajustar estoque em " + altura, altura: altura, tela: "TelaPeca", props: {produtoId: "p1"}, titulo: "Ajustar estoque", abrir: j => j.abrirCom("p1", "3", "UN"), botao: "Ajustar"},
                   {tag: "Fechar o caixa em " + altura, altura: altura, tela: "TelaCaixa", props: {}, titulo: "Fechar o caixa", abrir: j => j.abrirCom(), botao: "Fechar e imprimir"},
                   {tag: "Sangria em " + altura, altura: altura, tela: "TelaCaixa", props: {}, titulo: "Sangria", abrir: j => j.abrirCom("sangria"), botao: "Confirmar"},
                   {tag: "Motivo em " + altura, altura: altura, tela: "TelaTrocas", props: {}, titulo: "",
                    abrir: j => j.perguntar("Cancelar o vale-troca?", "O vale deixa de valer. A devolução continua registrada, e a peça continua no estoque.", "Cancelar o vale", () => ({ok: true})), botao: "Cancelar o vale"})
        return l
    }
    function test_o_botao_da_janelinha_continua_a_vista(d) {
        init_do_caso()
        com({})
        ir(d.tela, d.props)
        tamanho(1366, d.altura)
        const j = d.titulo === "" ? todosOsPaineis(tela).find(p => typeof p.perguntar === "function") : acharPainel(tela, d.titulo)
        verify(j, "não achei a janelinha")
        d.abrir(j)
        tryVerify(() => j.opened, 2000)
        tresErros()
        const b = todos(j.contentItem, i => i.text === d.botao && i.clicked && aVista(i))[0]
        verify(b, "não achei o botão")
        const p = b.mapToItem(null, 0, 0), o = j.contentItem.parent.mapToItem(null, 0, 0)
        foto("janelinha_" + d.tag.replace(/ /g, "_"))
        verify(p.y >= o.y && p.y + b.height <= o.y + j.height + 0.5, "O_BOTAO_SAIU_DA_JANELINHA: " + (p.y + b.height) + " > " + (o.y + j.height))
        // Ela abre dentro do vão, com as pílulas embaixo (dono, 30/12/2026).
        verify(p.y >= partida.corteAgora && p.y + b.height <= partida.corteAgora + partida.folhaAgora + 0.5, "O_BOTAO_ESTA_ATRAS_DAS_PILULAS")
        // O campo do cursor também está à vista, no miolo.
        const campo = w.activeFocusItem
        if (d.altura === 690) {
            verify(campo && campo.cursorRectangle !== undefined, "o cursor não está num campo: " + campo)
            const c = campo.mapToItem(null, 0, 0)
            verify(c.y >= o.y && c.y + campo.height <= p.y, "O_CAMPO_ESTA_CORTADO")
        }
    }
    function todosOsPaineis(raiz) {
        const vistos = [], porVer = [raiz], l = []
        while (porVer.length) {
            const o = porVer.pop()
            if (!o || typeof o !== "object" || vistos.includes(o)) continue
            vistos.push(o)
            if (typeof o.titulo === "string" && o.alturaMaxima !== undefined) l.push(o)
            for (const nome of ["data", "resources"])
                if (o[nome] !== undefined && o[nome] !== null && o[nome].length !== undefined)
                    for (const f of Array.from(o[nome])) porVer.push(f)
        }
        return l
    }
}
"""


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else str(AQUI.parents[1])
    fotos = os.environ.get("RUSTINHO_FOTOS", "")
    if fotos:
        os.makedirs(fotos, exist_ok=True)
    with TemporaryDirectory(prefix="rustinho-023-") as pasta:
        try:
            os.environ["QML_IMPORT_PATH"] = partida_real.compilar(raiz, pasta)
        except partida_real.Inconclusivo as e:
            print(f"INCONCLUSIVO: {e}")
            return 2
        return bancada.rodar(raiz, CENA.replace("FOTOS", '"' + fotos + '"'), api=API, extras=dict(partida_real.TIPOS, Sistema=SISTEMA),
                             casos=[c if "::" in c else "Telas023::" + c for c in sys.argv[2:]], tempo=300)


if __name__ == "__main__":
    sys.exit(main())
