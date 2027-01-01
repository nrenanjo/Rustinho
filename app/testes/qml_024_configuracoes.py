#!/usr/bin/env python3
"""024 T049. Configurações: o que a pessoa digita não se perde, "Salvar" grava o que diz e a guia acende (02f §0.2).

O programa inteiro (Main.qml) e a tela de verdade, com o núcleo de mentira.

- D1: o F2 e o "Salvar" (o do alto e o da própria parte) gravam só a parte à vista e dizem o que falta nas outras, mesmo
  quando a gravação é recusada ou a pessoa desiste; numa parte que não tem o que salvar, abrem a que falta; com janelinha
  aberta, nada. O campo que sai de vista larga o teclado;
- D2: a releitura durante um backup não mexe no que a pessoa mudou; a senha do gerente também não;
- D3: ajuste de Backup por salvar é "Não salvo", espera a pessoa ir a outra parte e voltar, e a saída pergunta;
- D4: o "Salvar" da pergunta grava todas as partes, na ordem; se uma for recusada, para nela, à vista e com o erro; se a
  pessoa fechar a senha do gerente ou a prévia dos preços, para ali e diz o que falta, no mesmo aviso do erro; duas partes
  da loja por salvar gravam a loja uma vez só;
- D5: a guia "Itens de XML para conferir" acende os botões da disputa, passa à próxima e volta na última; retirado o
  caixa ou aceito o registro que a guia pediu, a volta também espera o que está por salvar; salvar outra parte com a guia
  por resolver não tira a pessoa de lá;
- o número digitado numa pílula não escreve em campo nenhum, e o F2 não grava nada diferente;
- quem não é gerente e vai direto a Caixas, Histórico ou Backup digita a senha do gerente uma vez só;
- com a loja já liberada, abrir a Simultaneidade relê a troca de dados, sem apagar o que a pessoa digitou;
- D7, D8 e o subtítulo das pendências: os textos; D10: a lista de registros diz quantos ficaram fora dela.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_configuracoes.py [raiz] [caso...]
"""
import os
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

# O que o chamarGerente e as gravações demoradas usam a mais do Api.
API = bancada.API.replace("    function esquecer(canal) {}\n", """    function esquecer(canal) {}
    property bool consultasSuspensas: false
    signal conferirConsultas()
    function comandoAtivo() { return consultasSuspensas }
    function comResumo(cmd, d) { return d }
    function gerentesParaEscolher() { return [] }
    function comGerenteEscolhido(d) { return d }
    // Como no programa: a resposta chega depois, com a janelinha que pediu já fechada.
    function chamarDemorado(cmd, dados, texto, depois) {
        const previa = cmd === "precos_previa"
        if (previa) {
            consultasSuspensas = true
            esperaComecou(texto)
        }
        const r = responder(cmd, dados)
        Qt.callLater(() => {
            if (previa) {
                consultasSuspensas = false
                esperaTerminou()
            }
            depois(r)
        })
    }
    function chamarAperto(painel, cmd, dados, depois) { chamarDemorado(cmd, dados, "", depois) }
""")
# O Main relê o estado do programa depois de cada gravação da loja.
SISTEMA = bancada.SISTEMA.replace("    function fazendo()", "    function movimento_reduzido_sistema() { return false }\n    function fazendo()")
SISTEMA = SISTEMA.replace("signal aberto", "signal salvou(int pedido, string resposta)\n    signal aberto")
SISTEMA = SISTEMA.replace("signal aberto", "function olho_restante_ms() { return 14000 }\n    signal aberto")

# Os mesmos dados da loja nas provas que entram por Início e Importar.
NUCLEO_CONFIG = """
    function novoNucleo() {
        return {
            gerente: true, recusas: ({}),
            config: {loja: "Loja", caixa: "Caixa 1", cnpj: "", uf: "", ufs: ["RJ", "SP"], endereco: "", telefone: "", imprimirDireto: false,
                     imprimirLocal: false, descontoPeca: "", descontoServico: "", crediarioMulta: "", crediarioJuros: "", crediarioCarencia: "", orcamentoValidade: "30",
                     rodapeVenda: "", rodapeOrcamento: "", rodapeOs: "", verLucro: false, versao: "0", pecas: 0, dados: "", dispositivo: "d1",
                     tabelas: [{numero: 1, nome: "Revenda", lucroPadrao: "", lucroServico: ""}]},
            permissoes: {acoes: [{id: "desconto", nome: "Dar desconto", soGerente: true}], usuarios: [{id: "u1", nome: "Ana", gerente: true}]},
            sync: {ligado: false, enderecos: "", interfaces: "", interfacesIgnoradas: [], pares: [], vpns: [], nomesResolvidos: [], referencias: [],
                   pendencias: 0, atrasadas: 0, quebradas: 0, meuEndereco: "", tarefasComFalha: []},
            backup: {pasta: "/copias", pastaPadrao: "/copias", hora: "18:00", dias: "30", temSenha: true, nuvem: false, rclone: false, drive: false,
                     driveNaVersao: false, ocupado: false, fazendo: "", lista: [], sincronizacao: false, protecao: null, loteErro: "",
                     reconectar: false, interrompida: null,
                     situacao: {ultimo: "", ultimoTamanho: 0, erro: "", nuvemUltimo: "", nuvemErro: ""}},
            conflitos: [], caixas: [], pendencias: []
        }
    }
"""

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "Configuracoes024"
    when: windowShown
    width: 200; height: 100
    property var w: null
    property var t: null
    property var n: null          // o que o núcleo de mentira tem gravado
    readonly property string emDisputa: "Código do fornecedor em disputa"

    function copia(x) { return JSON.parse(JSON.stringify(x)) }
""" + NUCLEO_CONFIG + """
    function conflito(id, oQue, resto) {
        return Object.assign({id: id, tipo: "", oQue: oQue, disputaFornecedor:oQue === emDisputa, podeManterEmLote:oQue !== emDisputa, texto: "Dois caixas mexeram.", quando: "12/12/2026", caixa: "Caixa 2", campos: [],
                              podeUsar: true, resolvido: "", tabela: "x", registroId: "", compensacao: "", juncao: null, mesmaPeca: null}, resto || {})
    }
    function disputasAbertas() { return n.conflitos.filter(c => c.disputaFornecedor && !c.resolvido).length }
    function resolver(id) {
        n.conflitos.forEach(c => { if (c.id === id) c.resolvido = "resolvido" })
        return {ok: true, dados: copia(n.conflitos)}
    }
    function respostas() {
        const ok = x => ({ok: true, dados: copia(x)})
        // Uma gravação: recusada, se o caso pedir; senão, fica no núcleo.
        const grava = (cmd, onde) => d => {
            if (n.recusas[cmd])
                return Object.assign({ok: false}, n.recusas[cmd])
            // Como em config.rs, o que a tela leu antes do pedido no vão acompanha a gravação, mas não é um ajuste.
            if (cmd === "config_salvar") {
                d = copia(d)
                delete d.cnpjLido
                delete d.ufLido
            }
            Object.assign(n[onde], d)
            // O que a tela tinha lido só serve para o núcleo comparar: não vira configuração.
            delete n[onde].cnpjLido
            delete n[onde].ufLido
            return ok(n[onde])
        }
        return {
            menu: ok({todos: []}), avisos_do_dia: ok([]), trabalho_listar: ok([]), produtos_buscar: ok({itens: [], total: 0, temMais: false}),
            // Loja da prova de disposição. As telas ainda conferem as permissões de consulta.
            olho_privacidade: p => ok({protegidos:[], liberados:p.grupos || [], autorizado:false}),
            lembranca_ler: p => Api.lerLembranca(p, w.estado, null),
            lembranca_guardar: p => p.de === w.estado.usuario.id
                    ? Api.guardarLembranca(p, w.estado) : {ok:false},
            permissao: () => ok({pode: n.gerente}),
            ajustes_livres_ler: () => ok(n.config),
            config_ler: () => ok(n.config), config_salvar: grava("config_salvar", "config"), computador_salvar: grava("computador_salvar", "config"),
            impressao_salvar: grava("impressao_salvar", "config"),
            gerente_ler: () => ok(n.permissoes),
            gerente_salvar: d => {
                if (n.recusas.gerente_salvar)
                    return Object.assign({ok: false}, n.recusas.gerente_salvar)
                n.permissoes.acoes.forEach(a => a.soGerente = d.acoes[a.id])
                return ok(n.permissoes)
            },
            sync_ler: () => ok(n.sync), sync_salvar: grava("sync_salvar", "sync"),
            backup_ler: () => ok(n.backup), backup_salvar: grava("backup_salvar", "backup"),
            caixas_conhecidos: () => ok({caixas: n.caixas, prazoDias: 7}), pendencias_listar: () => ok(n.pendencias),
            conflitos_listar: () => ok(n.conflitos), conflito_resolver: d => resolver(d.id),
            produto_juncao_escolher: () => resolver(n.conflitos.find(c => c.juncao && !c.resolvido).id),
            requisito_conferir: d => ok({id: d.id, falta: "Falta escolher.", satisfeito: d.id === "pecas.disputa" ? disputasAbertas() === 0
                                                                                                             : n.config.cnpj !== ""})
        }
    }

    function initTestCase() {
        Tema.tema = "dely"
        Tema.oculto = false
    }
    function init() {
        n = novoNucleo()
        Api.chamados = []
        Api.respostas = respostas()
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.showNormal()
        w.width = 1366
        w.height = 768
        Api.esperaTerminou()  // a cobertura de "aguarde" da abertura
        w.estado = {usuario: {id: "u1", nome: "Ana Souza", gerente: true}, loja: "Loja", caixa: "Caixa 1"}
        Api.respostas.estado = () => ({ok: true, dados: Object.assign({}, w.estado, {tema: "dely", loja: n.config.loja, caixa: n.config.caixa})})
        Tema.oculto = false
        verify(w.trocarPara("TelaPecas"))
        wait(150)
        w.requestActivate()
        tryCompare(w, "active", true)
    }
    function cleanup() {
        // A troca de tela termina, e o que esperava por ela (a volta da guia) acontece, antes de o programa fechar.
        tryVerify(() => !pilha().busy)
        wait(20)
        w.visible = false
        w.destroy()
        w = t = null
        wait(20)
    }

    function procurar(item, achar) {
        if (!item)
            return null
        if (achar(item))
            return item
        for (const f of item.children) {
            const r = procurar(f, achar)
            if (r)
                return r
        }
        return null
    }
    function naTela(achar) { return procurar(t, i => i.visible === true && achar(i)) }
    function pilha() { return procurar(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined) }
    function abrir(secao) {
        w.abrir("TelaConfiguracoes", {secao: secao || "loja"})
        tryVerify(() => String(pilha().currentItem).indexOf("TelaConfiguracoes") >= 0)
        t = pilha().currentItem
        // Com a tela ainda chegando, um clique de mouse cairia fora do lugar.
        tryVerify(() => !pilha().busy)
        passar(350)  // a entrada da tela
    }
    function ir(secao) {
        t.escolherSecao(secao)
        compare(t.secao, secao)
        wait(30)
    }
    function campo(rotulo) {
        const c = naTela(i => i.rotulo === rotulo && i.texto !== undefined)
        verify(c, "o campo não está à vista: " + rotulo)
        return c
    }
    function editar(rotulo, texto) {
        const c = campo(rotulo)
        c.texto = texto
        if (c.editado)
            c.editado()
    }
    function marcar(texto) {
        const m = naTela(i => i.text === texto && i.checked !== undefined)
        verify(m, texto)
        m.click()
    }
    function f2() { keyClick(Qt.Key_F2) }
    readonly property var gravacoes: ["config_salvar", "computador_salvar", "impressao_salvar", "gerente_salvar", "sync_salvar", "backup_salvar"]
    function gravados() { return Api.chamados.map(c => c.cmd).filter(c => gravacoes.includes(c)).join() }
    // 023: os avisos ficam no abismo, um embaixo do outro. "Não salvo" e "Guardado às" são da edição, e não de quem salva.
    function noAbismo() {
        const f = w.avisosDoAbismo
        return f.vivas().map(c => f.dizer(c)).filter(a => a.texto !== "Não salvo" && a.texto.indexOf("Guardado às") !== 0)
    }
    function avisos() { return noAbismo().map(a => a.texto).join(" | ") }
    function dispensar() { for (const a of noAbismo()) w.avisosDoAbismo.sair(a.chave, "toque") }
    function avisoAVista() { const l = noAbismo(); return l.length ? l[0].texto : "" }
    function disse(texto) { verify(avisos().indexOf(texto) >= 0, "faltou dizer: " + texto + ". Disse: " + avisos()) }
    function naJanelinha(achar) { return procurar(w.Overlay.overlay, i => i.visible === true && achar(i)) }
    function pergunta() { return procurar(w.Overlay.overlay, i => i.visible && i.objectName === "dialogoOutro") }
    function botaoDaPergunta(texto) { return procurar(w.Overlay.overlay, i => i.visible && i.text === texto && i.tipo !== undefined) }
    function sairESalvar() {
        w.retornar(true)
        tryVerify(() => pergunta() !== null, 2000, "a saída não perguntou")
        passar(250)
        compare(pergunta().text, "Salvar")
        pergunta().clicked()
        tryVerify(() => pergunta() === null)
    }

    // ---------------------------------------------------------------- D1
    function test_d09_campos_e_resultados_independentes() {
        const campos = "Ver e preencher Custo e % sobre o custo na ficha de peças e serviços"
        const resultados = "Resultados da loja, despesas, DRE gerencial e metas"
        n.permissoes.acoes.push({id:"custos_ficha",nome:campos,soGerente:true},
                                {id:"resultados",nome:resultados,soGerente:true})
        abrir()
        ir("gerente")
        for (const [nome,esperado] of [[campos,"true,false,true"], [resultados,"true,false,false"],
                                      [campos,"true,true,false"], [resultados,"true,true,true"]]) {
            marcar(nome)
            f2()
            compare(n.permissoes.acoes.map(a=>a.soGerente).join(),esperado)
            verify(!t.alterado)
        }
        compare(gravados(),Array(4).fill("gerente_salvar").join())
    }
    function test_p2_dialogo_com_nome_sem_espacos_cabe_na_janela_estreita() {
        w.width = 360
        w.height = 520
        const nome = "CopiaParaConferir".repeat(7) + ".rbk"
        w.confirmar("Conferir o nome",nome,"Fechar",()=>{})
        const corpo = () => naJanelinha(i => i.text === nome && i.paintedWidth !== undefined)
        tryVerify(()=>!!corpo())
        passar(410)
        verify(corpo().width > 0 && corpo().width <= w.width)
        verify(corpo().paintedWidth <= corpo().width + 1,"nome cortado à direita")
        verify(corpo().lineCount > 1)
        keyClick(Qt.Key_Escape)
        tryVerify(()=>!corpo())
    }
    function test_p1_arquivar_mostra_o_alcance_antes_de_confirmar() {
        const aviso = "Todas as partes desta mudança ficam de fora. Isso inclui os preços que ainda chegarem para esta peça, em todas as tabelas da mudança."
        n.pendencias = [{alteracaoId: "p1", lado: "recebida", estado: "esperando", caixa: "Caixa 2",
                         textoMotivo: "Parou no meio do caminho", oQue: "Cadastro de peça",
                         podeArquivar: true, avisoAoArquivar: aviso}]
        Api.respostas.pendencia_arquivar = () => ({ok: true, dados: []})
        abrir("caixas")
        verify(Api.chamados.some(c => c.cmd === "pendencias_listar"))
        naTela(i => i.text === "Pendências da troca de dados" && i.clicked).clicked()
        const botao = naTela(i => i.text === "Arquivar" && i.tipo !== undefined)
        verify(botao && botao.enabled)
        assentar(botao, 0)
        const r = rolagemDaTela()
        const y = botao.mapToItem(r.contentItem, 0, 0).y
        r.contentY = Math.max(0, Math.min(y - r.height / 2, r.contentHeight - r.height))
        tryVerify(() => dentroDaVista(botao))
        mouseClick(botao)
        tryVerify(() => naJanelinha(i => typeof i.text === "string" && i.text.includes(aviso)
                                      && i.text.includes("seu nome e o motivo")) !== null)
        const motivo = naJanelinha(i => i.entrada !== undefined && i.rotulo.indexOf("Motivo") === 0)
        verify(motivo !== null)
        motivo.texto = "Conferi no outro caixa"
        compare(motivo.texto, "Conferi no outro caixa")
        const confirmar = botaoDaPergunta("Arquivar")
        verify(confirmar && confirmar.enabled)
        assentar(confirmar, 0)
        // A janelinha se abre no vão: com ele andando, o clique não vai para lugar nenhum.
        tryVerify(() => w.telaPartida.comFolha && w.telaPartida.assentado && !w.telaPartida.descartando, 4000)
        verify(!Api.chamados.some(c => c.cmd === "pendencia_arquivar"))
        // O vão tem de ter parado: até lá, os cliques não vão para lugar nenhum (N6).
        tryVerify(() => !w.descartandoClique, 3000, "o vão não parou")
        mouseClick(confirmar)
        tryVerify(() => botaoDaPergunta("Arquivar") === null)
        const pedidos = Api.chamados.filter(c => c.cmd === "pendencia_arquivar")
        compare(pedidos.length, 1)
        compare(pedidos[0].dados.id, "p1")
        compare(pedidos[0].dados.motivo, "Conferi no outro caixa")
    }

    function test_p1_preco_espera_a_peca() {
        const aviso = "A peça ainda não chegou a este caixa. Espere a ficha chegar para usar o preço do outro caixa."
        n.conflitos = [conflito(1, "Preço da peça", {tabela: "produto_preco", podeUsar: false, texto: aviso})]
        w.abrir("TelaDuplicatas",{})
        tryVerify(()=>pilha().currentItem.objectName==="duplicatasXml" && !pilha().busy)
        t=pilha().currentItem
        const usar = () => naTela(i => i.text === "Usar a do outro caixa" && i.tipo !== undefined)
        verify(naTela(i => i.text === aviso))
        verify(usar() && !usar().enabled)
        compare(usar().motivoDesabilitado, aviso)
        verify(naTela(i => i.text === "Deixar como está" && i.enabled))
        n.conflitos = [conflito(1, "Preço da peça", {tabela: "produto_preco"})]
        t.carregarDuplicatas()
        tryVerify(() => usar() && usar().enabled)
    }

    function test_p1_historico_da_peca_que_voltou() {
        Api.respostas.troca_historico = () => ({ok: true, dados: {caixas: [], encerradas: [{
            oQue: "Peça e os preços dela", lado: "recebida", caixa: "Caixa 2", estado: "resolvida",
            textoMotivo: "A peça arquivada voltou.", criadoEm: "20/12", encerradaEm: "25/12", tentativas: 1,
            arquivadaPor: "Ana & Bia", arquivadaMotivo: "Preço < 10"
        }]}})
        abrir("historico")
        naTela(i => i.text === "Pendências encerradas" && i.clicked).clicked()
        const linha = naTela(i => typeof i.text === "string" && i.text.includes("A peça arquivada voltou."))
        verify(linha && linha.text.includes("resolvida em 25/12"))
        verify(linha.text.includes("arquivada por Ana &amp; Bia") && linha.text.includes("Preço &lt; 10"), linha.text)
    }

    function test_d1_f2_salva_a_parte_a_vista_data() {
        return [
            {tag: "caixas", secao: "caixas", mudar: () => editar("Endereço dos outros caixas", "caixa2"), grava: "sync_salvar"},
            {tag: "backup", secao: "backup", mudar: () => editar("Horário do backup", "19:45"), grava: "backup_salvar"},
            {tag: "gerente", secao: "gerente", mudar: () => marcar("Dar desconto"), grava: "gerente_salvar"}
        ]
    }
    function test_d1_f2_salva_a_parte_a_vista(d) {
        abrir()
        editar("Nome da loja", "Loja Nova")
        ir(d.secao)
        d.mudar()
        f2()
        compare(gravados(), d.grava)
        compare(t.secao, d.secao)
        compare(n.config.loja, "Loja", "a Loja foi gravada sem estar à vista")
        verify(t.alterado, "a Loja continua por salvar")
        disse("Falta salvar: Loja. Confira e toque em Salvar (F2).")
        // Outro F2: nada mais daqui para salvar. Mostra a Loja, com o que foi digitado, e só o seguinte a grava.
        f2()
        compare(gravados(), d.grava)
        compare(t.secao, "loja")
        compare(campo("Nome da loja").texto, "Loja Nova")
        f2()
        compare(gravados(), d.grava + ",config_salvar")
        compare(n.config.loja, "Loja Nova")
        verify(!t.alterado)
    }
    // A Loja, as Vendas, o Crediário e a Impressão se gravam de uma vez só, como sempre.
    function test_d1_loja_diz_o_que_falta() {
        abrir()
        ir("backup")
        editar("Horário do backup", "19:45")
        ir("caixas")
        editar("Endereço dos outros caixas", "caixa2")
        ir("vendas")
        editar("Vale por", "15")
        ir("receber")
        editar("Multa (uma vez)", "2")
        f2()
        compare(gravados(), "config_salvar")
        compare([n.config.orcamentoValidade, n.config.crediarioMulta].join(), "15,2")
        disse("Falta salvar: Caixas e Backup. Confira e toque em Salvar (F2).")
        compare(n.backup.hora, "18:00")
    }
    function test_d1_parte_sem_o_que_salvar_data() {
        return [{tag: "sobre", vai: "vendas"}, {tag: "aparencia", vai: "vendas"}, {tag: "caixas", vai: "vendas"},
                {tag: "historico", vai: "vendas"}, {tag: "corretor", vai: "corretor"}, {tag: "fiscal", vai: "fiscal"}]
    }
    function test_d1_parte_sem_o_que_salvar(d) {
        abrir()
        ir("vendas")
        editar("Vale por", "15")
        ir(d.tag)
        f2()
        compare(gravados(), "", "gravou o que não estava à vista")
        compare(t.secao, d.vai)
        disse("Falta salvar: Vendas.")
        ir("vendas")
        compare(campo("Vale por").texto, "15")
    }
    // O botão do alto faz o mesmo que o F2; e, sem mudança nenhuma, o F2 é o botão da própria parte.
    function test_d1_botao_do_alto() {
        abrir()
        ir("caixas")
        editar("Endereço dos outros caixas", "caixa2")
        const botao = () => naTela(i => i.text === "Salvar" && i.atalho === "F2")
        botao().clicked()
        compare(gravados(), "sync_salvar")
        compare(n.sync.enderecos, "caixa2")
        // Em Caixas, gravar de novo recomeça a troca de dados: sem mudança, o botão sai e o F2 não faz nada.
        compare(botao(), null)
        f2()
        compare(gravados(), "sync_salvar")
        ir("vendas")
        compare(botao(), null)  // R6. O botão só aparece depois de uma mudança.
        f2()
        compare(gravados(), "sync_salvar,config_salvar")
    }
    // O "Salvar" da própria parte segue a mesma regra.
    function test_d1_salvar_da_propria_parte_data() {
        return [{tag: "caixas", botao: "Salvar sincronização", rotulo: "Endereço dos outros caixas", grava: "sync_salvar", campo: "enderecos"},
                {tag: "backup", botao: "Salvar", rotulo: "Horário do backup", grava: "backup_salvar", campo: "hora"}]
    }
    function test_d1_salvar_da_propria_parte(d) {
        abrir()
        editar("Nome da loja", "Loja Nova")
        ir(d.tag)
        editar(d.rotulo, "19:45")
        const salvar = () => naTela(i => i.text === d.botao && (i.atalho === "F2") === (d.tag === "backup") && i.tipo !== undefined).clicked()
        n.recusas[d.grava] = {campo: d.campo, erro: "Confira aqui."}
        salvar()
        compare(campo(d.rotulo).erro, "Confira aqui.")
        disse("Falta salvar: Loja e " + (d.tag === "backup" ? "Backup" : "Caixas") + ".")
        n.recusas = ({})
        salvar()
        compare(gravados(), d.grava + "," + d.grava)
        disse("Falta salvar: Loja. Confira")
        compare(t.secao, d.tag)
        compare(n.config.loja, "Loja")
    }
    // Recusado, ou sem começar porque falta preencher: o que está por salvar nas outras partes também é dito.
    function test_d1_nao_salvou_diz_o_resto_data() {
        return [{tag: "recusado", secao: "backup", mudar: () => editar("Horário do backup", "errado"), fica: "backup", falta: "Loja e Backup"},
                {tag: "falta preencher", secao: "loja", mudar: () => editar("Nome deste computador", ""), fica: "loja", falta: "Loja e Backup"},
                {tag: "só esta parte", secao: "loja", mudar: () => editar("Nome deste computador", ""), so: true, fica: "loja", falta: ""}]
    }
    function test_d1_nao_salvou_diz_o_resto(d) {
        n.recusas.backup_salvar = {campo: "hora", erro: "Escreva o horário assim: 18:00."}
        abrir()
        if (!d.so) {
            editar("Nome da loja", "Loja Nova")
            ir("backup")
            editar("Horário do backup", "19:45")
        }
        ir(d.secao)
        d.mudar()
        f2()
        compare(t.secao, d.fica)
        verify(t.alterado)
        if (d.falta)
            disse("Falta salvar: " + d.falta + ". Confira e toque em Salvar (F2).")
        else
            verify(avisos().indexOf("Falta salvar") < 0, avisos())
    }
    // Só trocou de parte: o que se tecla depois não entra no campo que saiu de vista.
    function test_d1_campo_fora_de_vista_larga_o_teclado_data() {
        return [{tag: "backup", rotulo: "Horário do backup"}, {tag: "caixas", rotulo: "Endereço dos outros caixas"}, {tag: "vendas", rotulo: "Vale por"}]
    }
    function test_d1_campo_fora_de_vista_larga_o_teclado(d) {
        abrir(d.tag)
        const c = campo(d.rotulo)
        mouseClick(c)
        c.entrada.forceActiveFocus()
        c.texto = "19"
        c.entrada.cursorPosition = 2
        const p = naTela(i => i.ativa !== undefined && i.modelData !== undefined && i.modelData.nome === "Loja")
        verify(p)
        mouseClick(p)
        compare(t.secao, "loja")
        verify(!c.visible)
        tryVerify(() => !c.entrada.activeFocus, 1000, "o campo que saiu de vista ficou com o teclado")
        keyClick(Qt.Key_5)
        compare(c.texto, "19", "teclou na Loja e escreveu num campo que não se vê")
        verify(t.activeFocus, "o teclado saiu da tela")
        // De volta, o campo aceita o teclado como antes: quem está à vista não o perde.
        t.secao = d.tag
        c.entrada.forceActiveFocus()
        wait(50)
        verify(c.entrada.activeFocus)
        keyClick(Qt.Key_7)
        verify(c.texto !== "19")
    }
    // Recusado pelo F2, o campo com o erro aparece, mesmo que a pessoa esteja longe dele.
    function test_d1_recusado_fica_a_vista_data() {
        return [{tag: "backup", rotulo: "Horário do backup", cmd: "backup_salvar", campo: "hora", noFim: false},
                {tag: "caixas", rotulo: "Endereço dos outros caixas", cmd: "sync_salvar", campo: "enderecos", noFim: true}]
    }
    function test_d1_recusado_fica_a_vista(d) {
        w.height = 560
        n.sync.referencias = referencias(20, "inconsistente")
        abrir(d.tag)
        editar(d.rotulo, "errado")
        n.recusas[d.cmd] = {campo: d.campo, erro: "Confira aqui."}
        const c = campo(d.rotulo), r = rolagemDaTela()
        r.contentY = d.noFim ? r.contentHeight - r.height : 0
        verify(!dentroDaVista(c), "a prova precisa do campo fora da vista")
        f2()
        compare(c.erro, "Confira aqui.")
        tryVerify(() => dentroDaVista(c) && c.entrada.activeFocus, 3000, "o erro acendeu fora da vista")
    }
    function test_d1_janelinha_aberta() {
        abrir()
        editar("Nome da loja", "Loja Nova")
        w.retornar(true)
        tryVerify(() => pergunta() !== null)
        f2()
        compare(gravados(), "")
    }
    function test_toda_mudanca_tem_parte() {
        abrir()
        const chaves = Object.keys(t.dadosLoja())
        verify(chaves.length > 10)
        const daqui = [].concat(...Object.keys(t.camposDaLoja).map(s => t.camposDaLoja[s]))
        compare(chaves.filter(c => !daqui.includes(c)).join(), "", "mudança que o F2 não saberia onde mostrar")
    }

    // ---------------------------------------------------------------- D2
    function test_d2_releitura_do_backup() {
        n.backup.ocupado = true
        abrir("backup")
        const hora = campo("Horário do backup"), dias = campo("Guardar"), pasta = campo("Pasta dos backups")
        mouseClick(hora)
        hora.entrada.forceActiveFocus()
        hora.texto = "19:4"
        hora.entrada.cursorPosition = 2
        const lidas = Api.chamados.filter(c => c.cmd === "backup_ler").length
        // Mudaram por outro caminho: acompanha o campo em que ninguém mexeu; o que está sendo digitado, não.
        n.backup.dias = "45"
        n.backup.hora = "20:00"
        tryVerify(() => Api.chamados.filter(c => c.cmd === "backup_ler").length > lidas + 1, 5000, "não releu durante o backup")
        compare(hora.texto, "19:4", "a releitura apagou o que a pessoa digitava")
        compare(hora.entrada.cursorPosition, 2)
        compare(dias.texto, "45")
        compare(pasta.texto, "/copias")
        verify(t.alterado)
        // O fim do backup também relê.
        n.backup.ocupado = false
        tryVerify(() => avisos().indexOf("Backup feito e conferido.") >= 0, 4000)
        compare(hora.texto, "19:4")
        // Salvo, o campo mostra o que ficou gravado.
        hora.texto = "7:30"
        Api.respostas.backup_salvar = d => { Object.assign(n.backup, d, {hora: "07:30"}); return {ok: true, dados: copia(n.backup)} }
        f2()
        compare(hora.texto, "07:30")
        verify(!t.alterado, "salvo e ainda diz Não salvo")
    }
    function test_c16_f11_durante_a_recarga_da_lista_data() {
        return [{tag:"recarga antes", antes:true}, {tag:"recarga ao sair", antes:false}]
    }
    function test_c16_f11_durante_a_recarga_da_lista(d) {
        const caso = casosDaVolta["aceitar o registro"]
        caso.preparar()
        n.sync.ligado = false
        n.sync.enderecos = "caixa-de-teste"
        verify(w.guiar("requisito:" + caso.id, ""))
        tryVerify(() => String(pilha().currentItem).includes("TelaConfiguracoes") && !pilha().busy)
        t = pilha().currentItem
        const guia = guiaDaTela()
        tryVerify(() => !!guia.alvo && !guia.aguardandoChegada, 3500, "Faltou o primeiro destaque")
        const anterior = guia.alvo
        const entrada = campo("Endereço dos outros caixas").entrada
        entrada.forceActiveFocus()
        tryVerify(() => entrada.activeFocus)
        entrada.select(1, 4)
        compare(entrada.selectedText, "aix")
        n.sync.referencias = [Object.assign({}, n.sync.referencias[0], {oQue: "Venda de teste atualizada"})]
        if (d.antes)
            t.recarregarReferencias()
        keyClick(Qt.Key_F11)
        tryVerify(() => pilha().currentItem !== t && !pilha().busy)
        if (!d.antes)
            t.recarregarReferencias()
        // Ao perder o foco, o editor pode recolher a seleção.
        entrada.deselect()
        wait(400)
        verify(!guia.alvo)
        keyClick(Qt.Key_Escape)
        tryVerify(() => pilha().currentItem === t && !pilha().busy && !!w.guiaAtiva)
        tryVerify(() => !!t.alvoDaGuia("referencia") && t.alvoDaGuia("referencia")[0] !== anterior)
        tryVerify(() => guia.alvo === t.alvoDaGuia("referencia")[0], 1500,
                  "Ao voltar de F11, faltou o destaque na linha atualizada")
        tryVerify(() => entrada.activeFocus && entrada.selectedText === "aix", 1000,
                  "O destaque da lista perdeu o cursor ou a seleção do endereço")
    }

    function test_c16_f11_entre_a_luz_e_o_cursor() {
        n.config.uf = "SP"
        abrir()
        const origem = t
        const entrada = campo("CNPJ da loja").entrada
        verify(w.guiar("requisito:loja.uf_cnpj", ""))
        const pedido = w.guiaAtiva
        const guia = guiaDaTela()
        tryVerify(() => entrada.activeFocus && !!guia.alvo && !guia.aguardandoChegada)
        origem.alvoDaGuia("loja")[0].entrada.forceActiveFocus()
        const alvo = origem.alvoDaGuia("uf_cnpj")[0]
        origem.destacarCampoDaGuia(alvo)
        verify(guia.alvo === alvo, "O destaque deve estar no documento")
        verify(!guia.aguardandoChegada, "O campo deve estar à vista")
        verify(!entrada.activeFocus, "O foco ainda deve estar no nome da loja")
        // Suspender no mesmo turno, sem esperar o próximo evento do teclado.
        w.abrirBuscaLivreF11(true)
        tryVerify(() => pilha().currentItem !== origem && !pilha().busy)
        keyClick(Qt.Key_Escape)
        tryVerify(() => pilha().currentItem === origem && !pilha().busy && w.guiaAtiva === pedido)
        tryVerify(() => guia.alvo === alvo && entrada.activeFocus, 2000,
                  "A busca interrompeu a chegada do cursor sem rolagem")
    }

    function test_c16_f11_durante_a_rolagem_data() {
        return [{tag:"sem interrupção", busca:false}, {tag:"com F11", busca:true}]
    }
    function test_c16_f11_durante_a_rolagem(d) {
        n.config.uf = "SP"
        w.height = 520
        abrir()
        const origem = t
        const alvo = campo("CNPJ da loja")
        compare(campo("CNPJ da loja").texto, "")
        verify(naTela(i => i.rotulo === "Estado" && i.indice > 0), "O estado já deve estar preenchido")
        const area = naTela(i => i.objectName === "rolagemDasConfiguracoes")
        verify(!!area && area.contentHeight > area.height, "Faltou rolagem na ficha")
        area.contentY = area.contentHeight - area.height
        verify(w.guiar("requisito:loja.uf_cnpj", ""))
        const pedido = w.guiaAtiva
        const guia = guiaDaTela()
        tryVerify(() => guia.aguardandoChegada, 1500, "Não começou a rolar")
        if (d.busca) {
            keyClick(Qt.Key_F11)
            tryVerify(() => pilha().currentItem !== origem && !pilha().busy)
            verify(!w.guiaAtiva)
            const pausas = w.pilhaSuspensaoF11
            verify(pausas[pausas.length - 1].foco !== alvo.entrada)
            keyClick(Qt.Key_Escape)
            tryVerify(() => pilha().currentItem === origem && !pilha().busy && w.guiaAtiva === pedido)
        }
        tryVerify(() => guia.alvo === origem.alvoDaGuia("uf_cnpj")[0] && !guia.aguardandoChegada, 3500)
        tryVerify(() => alvo.entrada.activeFocus, 2000, "A luz voltou sem o cursor no campo")
    }

    function test_c16_f11_antes_do_primeiro_destaque() {
        abrir()
        const origem = t
        verify(w.guiar("requisito:loja.uf_cnpj", ""))
        const pedido = w.guiaAtiva
        verify(!!pedido && pedido.mesmaTela)
        verify(!guiaDaTela().alvo)
        w.abrirBuscaLivreF11(true)
        tryVerify(() => pilha().currentItem !== origem && !pilha().busy)
        verify(!w.guiaAtiva)
        wait(400)
        verify(!guiaDaTela().alvo)
        const acendeuPorBaixo = !!origem.campoAcesoDaGuia
        w.voltar()
        tryVerify(() => pilha().currentItem === origem && !pilha().busy && w.guiaAtiva === pedido)
        tryVerify(() => guiaDaTela().alvo === origem.alvoDaGuia("uf_cnpj")[0], 3500,
                  "Ao voltar de F11, faltou destacar os campos da loja")
        verify(!acendeuPorBaixo, "A tela escondida tentou destacar durante o F11")
    }

    function test_c16_retirar_da_pilha_nao_transfere_foco() {
        const c = Qt.createComponent("rustinho/TelaConfiguracoes.qml")
        compare(c.status, Component.Ready, c.errorString())
        const fora = c.createObject(null)
        verify(!!fora)
        const origem = pilha().currentItem
        try {
            pilha().push(fora, StackView.Immediate)
            tryVerify(() => fora.completo && pilha().currentItem === fora)
            fora.guia = {requisito: {campos: ["loja"]}}
            fora.mostrarCampoDaGuia()
            pilha().pop(StackView.Immediate)
            tryVerify(() => pilha().currentItem === origem)
            wait(200)
            verify(ServicosDaTela.disponivel)
            verify(fora.campoAcesoDaGuia === null)
            verify(fora.retiradaDaPilha)
        } finally {
            if (pilha().currentItem === fora)
                pilha().pop(StackView.Immediate)
            fora.destroy()
            wait(10)
        }
    }

    function test_c16_validacao_fora_da_janela_da_pilha() {
        const c = Qt.createComponent("rustinho/TelaConfiguracoes.qml")
        compare(c.status, Component.Ready, c.errorString())
        const fora = c.createObject(null, {width: 1366, height: 768})
        verify(!!fora)
        try {
            tryVerify(() => fora.completo)
            w.validacaoAtiva = {tela: w}
            fora.secao = "aparencia"
            verify(w.validacaoAtiva && w.validacaoAtiva.tela === w)
            fora.secao = "loja"
            w.validacaoAtiva = {tela: fora}
            fora.secao = "aparencia"
            verify(!w.validacaoAtiva, "A aba anterior ficou em validação fora da janela")
        } finally {
            w.encerrarValidacaoProgressiva()
            fora.destroy()
            wait(10)
        }
    }

    function test_d2_guia_desiste_antes_de_abrir_configuracoes() {
        n.gerente = false
        w.estado = Object.assign({}, w.estado, {usuario:{id:"u2",nome:"Bia",gerente:false}})
        const origem = pilha().currentItem, inicio = pilha().depth
        const voltou = []
        for (let i = 0; i < 2; ++i) {
            verify(w.guiar("requisito:caixas.referencia|recebimento|exemplo", "", x => voltou.push(x)))
            esperarSenha()
            compare(pilha().depth, inicio)
            compare(pilha().currentItem, origem)
            desistir()
            tryCompare(w, "guiaAtiva", null, 1200)
            tryCompare(voltou, "length", i + 1)
            compare(voltou[i], false)
            compare(pilha().currentItem, origem)
            compare(w.estado.usuario.id, "u2")
            verify(!Api.chamados.some(c => c.cmd === "config_ler"))
        }
    }

    function abrirImpressaoDoCaixa() {
        n.gerente = false
        w.estado = Object.assign({}, w.estado, {usuario: {id: "u2", gerente: false}})
        abrir("impressao")
        verify(t.semGerente && !t.completo)
    }
    function test_impressao_e_o_atalho_do_backup() {
        Api.respostas.ajustes_livres_ler = () => ({ok: true, dados: {imprimirDireto: false, imprimirLocal: false, rodapeVenda: "",
            rodapeOrcamento: "", rodapeOs: "", versao: "0", pecas: 0, dados: "", dispositivo: "d1"}})
        abrirImpressaoDoCaixa()
        editar("Comprovante de venda", "Conferir na entrega")
        marcar("Mostrar o local da peça (prateleira) no comprovante de venda")
        const antes = t.dadosDaImpressao()
        // O botão do aviso do modo seguro.
        w.estado = Object.assign({}, w.estado, {modoSeguro: true})
        w.guiarModoSeguro()
        esperarSenha()
        verify(!t.completo)
        Api.respostas.gerente_liberar = d => {
            verify(d.acoes.includes("backup") && d.acoes.includes("configuracoes"))
            n.gerente = true
            return {ok: true, dados: {}}
        }
        digitarSenha("certa")
        tryCompare(t, "secao", "backup")
        compare(t.dadosDaImpressao(), antes)
        compare(t.secoesMudadas(), ["impressao"])
        ir("loja")
        compare(campo("Nome deste computador").texto, n.config.caixa)
        ir("impressao")
        f2()
        compare(gravados(), "impressao_salvar")
    }
    function test_falha_ao_liberar_mantem_impressao() {
        Api.respostas.ajustes_livres_ler = () => ({ok:true, dados:copia(n.config)})
        abrirImpressaoDoCaixa()
        editar("Comprovante de venda", "Conferir na entrega")
        Api.respostas.config_ler = {ok:false, erro:"Falhou a leitura."}
        n.gerente = true
        t.liberar()
        wait(100)
        verify(pilha().currentItem === t && t.semGerente && !t.completo)
        compare(campo("Comprovante de venda").texto, "Conferir na entrega")
        verify(t.alterado)
    }
    function test_comissao_mudar_de_pagina_mantem_edicao_e_valor_anterior() {
        let taxa = "2"
        Api.respostas.config_comissao_ler = d => ({ok:true, dados:{
            usuarioId:d.usuarioId || "u1", nome:"Teste", percentual:taxa, de:"01/12/2026", ate:"31/12/2026",
            comissao:"0,00", vendido:"0,00", vendas:0, totalItens:10, itens:[], fechamentos:[]
        }})
        abrir("comissao")
        const a = naTela(i => i.objectName === "abaComissao")
        const campoTaxa = naTela(i => i.objectName === "taxaVendedor")
        compare(campoTaxa.texto, "2")
        campoTaxa.texto = "4"
        taxa = "3"
        a.consultar("u1", 1)
        compare(a.pagina, 1)
        compare(campoTaxa.texto, "4")
        Api.respostas.config_comissao_salvar = {ok:false, campo:"anterior", erro:"O percentual mudou."}
        a.salvar(false)
        const pedido = Api.chamados.find(c => c.cmd === "config_comissao_salvar").dados
        compare(pedido.anterior, "2")
        compare(pedido.percentual, "4")
        compare(a.dados.percentual, "3")
        compare(campoTaxa.texto, "4")
        a.consultar("u2")
        compare(campoTaxa.texto, "3")
    }
    function test_comissao_corrigir_data_preserva_taxa_da_mesma_pessoa() {
        Api.respostas.config_comissao_ler = d => d.ate === "31/11/2026"
            ? {ok:false, campo:"ate", erro:"Confira a data."}
            : {ok:true, dados:{usuarioId:d.usuarioId || "u1", nome:"Teste", percentual:"2",
                de:"01/12/2026", ate:"31/12/2026", comissao:"0,00", vendido:"0,00", vendas:0}}
        abrir("comissao")
        const a = naTela(i => i.objectName === "abaComissao")
        const taxa = naTela(i => i.objectName === "taxaVendedor")
        taxa.texto = "4"
        editar("Até", "31/11/2026")
        a.consultar("")
        verify(!a.dados)
        editar("Até", "31/12/2026")
        a.consultar("")
        compare(taxa.texto, "4")
        a.consultar("u2")
        compare(taxa.texto, "2")
    }
    function test_comissao_da_peca_mudou_em_outro_caixa() {
        let taxa = "2"
        Api.respostas.produto_abrir = () => ({ok:true, dados:{nome:"Peça de teste", comissao:taxa}})
        Api.respostas.config_comissao_ler = {ok:true, dados:{usuarioId:"u1", nome:"Teste", percentual:"",
            de:"01/12/2026", ate:"31/12/2026", comissao:"0,00", vendido:"0,00", vendas:0}}
        abrir("comissao")
        const a = naTela(i => i.objectName === "abaComissao")
        a.abrirItem("p1")
        const exc = naTela(i => i.objectName === "taxaItem")
        exc.texto = "0"
        taxa = "3"
        Api.respostas.config_comissao_salvar = {ok:false, campo:"anterior", erro:"O percentual mudou."}
        a.salvar(true)
        compare(a.itemEscolhido.percentual, "3")
        compare(exc.texto, "0")
        verify(exc.erro.includes("3"))
        a.abrirItem("p2")
        compare(exc.texto, "3")
        compare(exc.erro, "")
    }
    // A taxa digitada vale como o resto da tela: o F2 e o Enter gravam, trocar de aba não apaga, e sair pergunta.
    function comissaoDe(taxas) {
        const pedidos = []
        Api.respostas.usuarios_listar = {ok:true, dados:[{id:"u1", nome:"Teste"}, {id:"u2", nome:"Ana"}]}
        Api.respostas.config_comissao_ler = d => ({ok:true, dados:{usuarioId:d.usuarioId || "u1", nome:d.usuarioId === "u2" ? "Ana" : "Teste",
            percentual:taxas[d.usuarioId || "u1"], de:"01/12/2026", ate:"31/12/2026", comissao:"0,00", vendido:"0,00", vendas:0}})
        Api.respostas.config_comissao_salvar = d => { pedidos.push(d); taxas[d.usuarioId] = d.percentual; return {ok:true, dados:{}} }
        abrir("comissao")
        return pedidos
    }
    function digitarTaxa(texto) {
        const c = naTela(i => i.objectName === "taxaVendedor")
        verify(c, "a taxa não está à vista")
        c.focar()
        c.entrada.selectAll()
        for (const l of texto) keyClick(l)
        compare(c.texto, texto)
        return c
    }
    function test_comissao_f2_e_enter_salvam() {
        const pedidos = comissaoDe({u1:"2", u2:"1"})
        verify(!t.alterado)
        digitarTaxa("4")
        verify(t.alterado, "A_TAXA_NAO_CONTA_COMO_NAO_SALVA")
        f2()
        tryVerify(() => pedidos.length === 1, 2000, "O_F2_NAO_SALVOU_A_TAXA")
        compare([pedidos[0].usuarioId, pedidos[0].anterior, pedidos[0].percentual], ["u1", "2", "4"])
        verify(!t.alterado)
        disse("Percentual salvo.")
        digitarTaxa("5")
        keyClick(Qt.Key_Return)
        tryVerify(() => pedidos.length === 2, 2000, "O_ENTER_NAO_SALVOU_A_TAXA")
        compare(pedidos[1].percentual, "5")
        // Sem nada novo, nenhum dos dois grava de novo.
        keyClick(Qt.Key_Return)
        f2()
        wait(50)
        compare(pedidos.length, 2)
    }
    function test_comissao_nao_se_perde_ao_trocar_de_aba() {
        const pedidos = comissaoDe({u1:"2", u2:"1"})
        digitarTaxa("4")
        ir("loja")
        verify(t.alterado)
        verify(!naTela(i => i.objectName === "taxaVendedor"), "a comissão ficou à vista em outra aba")
        editar("Nome da loja", "Loja nova")
        f2()
        tryVerify(() => gravados() === "config_salvar", 2000)
        disse("Falta salvar: Comissão")
        compare(pedidos.length, 0)
        ir("comissao")
        compare(naTela(i => i.objectName === "taxaVendedor").texto, "4", "TROCAR_DE_ABA_APAGOU_A_TAXA")
        ir("loja")
        w.retornar(true)
        tryVerify(() => pergunta() !== null, 2000, "SAIU_SEM_PERGUNTAR")
        passar(250)
        pergunta().clicked()
        tryVerify(() => pedidos.length === 1, 2000, "o Salvar da pergunta não gravou a taxa")
        compare(pedidos[0].percentual, "4")
    }
    function test_comissao_trocar_de_pessoa_avisa() {
        const pedidos = comissaoDe({u1:"2", u2:"1"})
        const a = naTela(i => i.objectName === "abaComissao")
        digitarTaxa("4")
        a.semPerder(a.taxaMudou, "Teste", () => a.consultar("u2"))
        compare(a.dados.usuarioId, "u1", "TROCOU_DE_PESSOA_SEM_AVISAR")
        disse("A taxa de Teste ainda não foi salva.")
        compare(naTela(i => i.objectName === "taxaVendedor").texto, "4")
        compare(pedidos.length, 0)
    }
    function test_impressao_sem_leitura_nao_grava_em_branco() {
        n.config.rodapeVenda = "Conferir na entrega"
        Api.respostas.ajustes_livres_ler = {ok: false, erro: "Falhou a leitura."}
        abrirImpressaoDoCaixa()
        f2()
        compare(gravados(), "")
        verify(!naTela(i => i.rotulo === "Comprovante de venda"))
        ir("aparencia")
        Api.respostas.ajustes_livres_ler = () => ({ok: true, dados: copia(n.config)})
        ir("impressao")
        compare(campo("Comprovante de venda").texto, n.config.rodapeVenda)
    }
    function test_usuarios_f2_na_lista_nao_salva_a_ficha_escondida() {
        w.width = 480
        w.abrir("TelaUsuarios")
        tryVerify(() => String(pilha().currentItem).includes("TelaUsuarios") && !pilha().busy)
        t = pilha().currentItem
        t.novo()
        editar("Nome", "Operador de teste")
        const senha = naTela(i => i.senha === true && i.texto !== undefined)
        senha.texto = "x"
        w.retornar(true)
        verify(!senha.visible)
        f2()
        verify(!Api.chamados.some(c => c.cmd === "usuario_salvar"), "F2 enviou a ficha que saiu de vista")
        verify(!senha.texto)
        w.width = 1366
        tryVerify(() => senha.visible)
        compare(campo("Nome").texto, "Operador de teste")
        f2()
        verify(Api.chamados.some(c => c.cmd === "usuario_salvar"))
    }
    function test_fim_da_consulta_do_backup_fecha_a_lista_de_gerentes() {
        abrir("backup")
        editar("Horário do backup", "19:45")
        const b = procurar(t, i => i.pedirSenhaDe !== undefined)
        b.pedirSenhaDe = {quando: "ontem"}
        b.gerentesDoReparo = n.permissoes.usuarios
        const nomes = naTela(i => i.objectName === "gerenteDoReparo")
        nomes.abrirEscolha()
        const lista = nomes.janelaDeEscolha
        tryVerify(() => lista.opened && lista.opcoes.length > 0)
        Api.consultasSuspensas = true
        const oculta = lista.opacity === 0
        Api.consultasSuspensas = false
        compare(lista.opacity, 1)
        Api.respostas.permissao = p => ({ok: true, dados: {pode: p.acao !== "backup"}})
        Api.conferirConsultas()
        tryCompare(t, "verBackup", false)
        verify(!lista.visible && lista.opcoes.length === 0)
        verify(oculta)
        verify(t.backupMudou)
    }
    function test_f2_nao_reabre_caixas_sem_autorizacao_data() {
        return [{tag:"F2"}, {tag:"guia"}, {tag:"sair"}]
    }
    function test_f2_nao_reabre_caixas_sem_autorizacao(d) {
        w.estado = Object.assign({}, w.estado, {usuario: {id:"u2", gerente:false}})
        let pode = true
        Api.respostas.permissao = p => ({ok:true, dados:{pode: pode || !["backup","simultaneidade"].includes(p.acao)}})
        abrir("caixas")
        const endereco = "Endereço dos outros caixas"
        editar(endereco, "caixa-teste")
        pode = false
        Api.conferirConsultas()
        tryCompare(t, "verSimultaneidade", false)
        if (d.tag === "sair") {
            n.recusas.sync_salvar = {campo:"gerente", erro:"Só o gerente pode."}
            sairESalvar()
        } else if (d.tag === "guia") {
            verify(t.voltaEsperaOSalvar())
        } else {
            f2()
        }
        verify(!naTela(i => i.rotulo === endereco))
        esperarSenha()
        desistir()
        verify(!naTela(i => i.rotulo === endereco))
        compare(t.secao, "loja")
        pode = true
        f2()
        tryCompare(t, "secao", "caixas")
        compare(campo(endereco).texto, "caixa-teste")
    }
    function test_minha_senha_sai_ao_trocar_de_aba() {
        abrir()
        const campos = ["Senha atual", "Nova senha", "Repita a nova senha"].map(campo)
        for (const c of campos) c.texto = "x"
        editar("Nome deste computador", "Teste")
        ir("sobre")
        verify(campos.every(c => !c.texto), "a senha ficou na aba escondida")
        ir("loja")
        compare(campo("Nome deste computador").texto, "Teste")
    }
    function test_fechou_a_autorizacao_do_cadastro() {
        n.gerente = false
        w.estado = Object.assign({}, w.estado, {usuario: {id: "u2", gerente: false}})
        Api.respostas.usuario_salvar = {ok: false, campo: "gerente", erro: "Só o gerente pode."}
        w.chamarGerenteDemorado("usuario_salvar", {senha: "x", senha2: "x"}, "", () => {})
        esperarSenha()
        const j = w.janelinhasAbertas[0], c = campoDaSenha()
        verify(!!j.dados)
        c.texto = "x"
        desistir()
        verify(!c.texto)
        verify(!j.dados, "o pedido com os campos de senha ficou na janela principal")
    }
    // A loja restrita só abre após a senha. Cada autorização vale para o pedido exibido.
    function trancarALoja(livres) {
        n.gerente = false
        w.estado = Object.assign({}, w.estado, {usuario:{id:"u2",nome:"Bia",gerente:false}})
        Api.respostas.permissao = d => ({ok:true, dados:{pode: d.consulta && livres.includes(d.acao)}})
        Api.respostas.gerente_liberar = d => {
            if (d.senha !== "certa")
                return {ok:false, erro:"A senha não confere.", campo:"senha"}
            if (d.comando)
                n.recusas[d.comando] = null
            else
                livres.push(...(d.acoes || [d.acao]))
            return {ok:true, dados:{}}
        }
    }
    function abrirComSenhaDaLoja() {
        const livres = []
        trancarALoja(livres)
        w.abrir("TelaConfiguracoes", {secao:"loja"})
        esperarSenha()
        verify(!Api.chamados.some(c => c.cmd === "config_ler"))
        digitarSenha("errada")
        tryVerify(() => campoDaSenha() !== null && campoDaSenha().erro === "A senha não confere.")
        verify(!Api.chamados.some(c => c.cmd === "config_ler"))
        digitarSenha("certa")
        tryVerify(() => String(pilha().currentItem).includes("TelaConfiguracoes") && !pilha().busy && pilha().currentItem.completo)
        t = pilha().currentItem
        passar(350)
        compare(livres.join(), "configuracoes")
        verify(!t.verSimultaneidade && !t.verBackup && !t.verGerente && !t.verComissao)
        compare(w.estado.usuario.id, "u2")
    }
    // Quem vai direto a uma parte da Simultaneidade digita a senha do gerente uma vez, e ela não abre mais do que essas partes.
    function test_d2_uma_senha_so_data() {
        const ir = secao => () => w.abrir("TelaConfiguracoes", {secao: secao})
        return [{tag: "caixas", secao: "caixas", ir: ir("caixas")}, {tag: "histórico", secao: "historico", ir: ir("historico")},
                {tag: "backup", secao: "backup", ir: ir("backup")},
                {tag: "caixas já com as configurações abertas a todos", secao: "caixas", ir: ir("caixas"), livres: ["configuracoes"]},
                {tag: "backup do modo seguro", secao: "backup", ir: () => w.guiarModoSeguro()},
                {tag: "backup do modo seguro, da Impressão", secao: "backup", impressao: true, ir: () => w.guiarModoSeguro()},
                {tag: "histórico pelas Duplicatas", secao: "historico", duplicatas: true,
                 ir: () => naTela(i => i.text === "Ver no histórico").clicked()},
                {tag: "caixas pela guia", secao: "caixas", ir: () => w.guiar("requisito:caixas.referencia|recebimento|exemplo", "", () => {})}]
    }
    function test_d2_uma_senha_so(d) {
        const livres = d.livres || [], direto = "Imprimir direto na impressora padrão (sem abrir o PDF antes)"
        trancarALoja(livres)
        if (d.tag.includes("modo seguro"))
            w.estado = Object.assign({}, w.estado, {modoSeguro: true})
        if (d.duplicatas) {
            n.conflitos = [conflito(1, "Peça", {registroId:"r1", tabela:"produto"})]
            w.abrir("TelaDuplicatas", {})
            tryVerify(() => pilha().currentItem.objectName === "duplicatasXml" && !pilha().busy)
            t = pilha().currentItem
        }
        if (d.impressao) {
            w.abrir("TelaConfiguracoes", {})
            tryVerify(() => String(pilha().currentItem).includes("TelaConfiguracoes") && !pilha().busy)
            t = pilha().currentItem
            passar(350)
            marcar(direto)
        }
        const antes = pilha().currentItem, fundo = pilha().depth
        d.ir()
        // Desistir deixa a pessoa onde estava, sem abrir nada.
        esperarSenha()
        desistir()
        tryCompare(w, "guiaAtiva", null, 1200)
        compare(pilha().currentItem, antes)
        const leu = () => Api.chamados.some(c => ["config_ler", "backup_ler", "auditoria_listar", "troca_historico"].includes(c.cmd))
        verify(!leu() && !Api.chamados.some(c => c.cmd === "gerente_liberar"))
        // A senha leva à parte pedida.
        d.ir()
        digitarSenha("errada")
        tryVerify(() => campoDaSenha() !== null && campoDaSenha().erro === "A senha não confere.")
        compare(pilha().currentItem, antes)
        verify(!leu())
        const tentativas = () => Api.chamados.filter(c => c.cmd === "gerente_liberar").length
        compare(tentativas(), 1)
        digitarSenha("certa")
        tryVerify(() => String(pilha().currentItem).includes("TelaConfiguracoes") && !pilha().busy)
        passar(500)
        t = pilha().currentItem
        verify(campoDaSenha() === null, "pediu a senha do gerente de novo")
        compare(tentativas(), 2)
        compare(w.estado.usuario.id, "u2")
        compare(t.secao, d.secao)
        compare(pilha().depth, d.impressao ? fundo : fundo + 1)
        compare(livres.slice().sort().join(), "backup,configuracoes,simultaneidade")
        verify(!t.verGerente && !t.verComissao)
        // As outras partes também abrem, e o que a pessoa já tinha mudado continua por salvar.
        ir("vendas")
        if (d.impressao) {
            ir("impressao")
            verify(naTela(i => i.text === direto && i.checked === true), "a senha do gerente desfez a escolha")
            verify(t.alterado)
        }
    }
    function test_d2_senha_do_gerente_data() { return [{tag: "liberar"}, {tag: "simultaneidade"}, {tag: "fiscal"}] }
    function test_d2_senha_do_gerente(d) {
        abrirComSenhaDaLoja()
        editar("Nome deste computador", "Balcão")
        if (d.tag === "liberar")
            t.liberar()
        else
            t.escolherSecao(d.tag)
        if (d.tag === "simultaneidade") {
            digitarSenha("certa")
            tryCompare(t, "verSimultaneidade", true)
        }
        verify(t.completo)
        t.secao = "loja"
        compare(campo("Nome deste computador").texto, "Balcão", "a senha do gerente apagou o que a pessoa digitou")
        compare(campo("Nome da loja").texto, "Loja")
        verify(t.alterado)
        n.recusas.config_salvar = {campo:"gerente", erro:soGerente}
        f2()
        esperarSenha()
        compare(n.config.caixa, "Caixa 1")
        digitarSenha("certa")
        tryVerify(() => n.config.caixa === "Balcão")
        compare(w.estado.usuario.id, "u2")
    }
    // Dono, 29/12/2026: a Impressão se salva sem senha, também com o resto da tela aberto pela senha do gerente.
    function test_d2_senha_do_gerente_e_a_impressora() {
        const direto = "Imprimir direto na impressora padrão (sem abrir o PDF antes)"
        abrirComSenhaDaLoja()
        ir("impressao")
        marcar(direto)
        t.escolherSecao("simultaneidade")
        digitarSenha("certa")
        tryCompare(t, "verSimultaneidade", true)
        ir("impressao")
        verify(t.completo)
        verify(naTela(i => i.text === direto && i.checked === true), "a senha do gerente desfez a escolha")
        verify(t.alterado)
        n.recusas.config_salvar = {campo:"gerente", erro:soGerente}
        f2()
        compare(n.config.imprimirDireto, true)
        verify(!t.alterado)
        compare(Array.from(ServicosDaTela.janelinhasAbertas).length, 0, "pediu a senha")
    }
    function test_r8_historico_data() {
        return [{tag:"direto",direto:true},{tag:"pela loja"},{tag:"tardia",tardia:true}]
    }
    function test_r8_historico(d) {
        let falhas=d.tardia?2:0, leituras=0
        let salvo={textos:{"configuracoes/historico":"teste de acesso"}}
        const chave="busca/TelaConfiguracoes"
        Api.respostas.lembranca_ler=p=>{
            if(p.tela!==chave) return {ok:false}
            leituras++
            if(falhas-->0) return {ok:false}
            return Api.lerLembranca(p, w.estado, salvo)
        }
        Api.respostas.lembranca_guardar=p=>{
            if(p.tela!==chave||p.de!=="u1") return {ok:false}
            const r = Api.guardarLembranca(p, w.estado)
            if (r.ok) salvo = p.estado
            return r
        }
        abrir(d.direto?"historico":"loja")
        if(!d.direto) {
            compare(leituras,0)
            t.escolherSecao("simultaneidade")
        }
        compare(t.secao,"historico")
        const filtro=naTela(i=>i.dica==="Filtrar por usuário, caixa ou o que foi feito"&&!!i.entrada)
        verify(!!filtro)
        verify(leituras>0,"abrir o histórico autorizado deve consultar a busca")
        compare(salvo?.textos?.["configuracoes/historico"],"teste de acesso","a tela não pode limpar a busca ao abrir")
        tryCompare(filtro,"texto","teste de acesso",3000)
        filtro.texto="teste novo"
        compare(salvo.textos["configuracoes/historico"],"teste novo")
        ir("loja")
        t.escolherSecao("simultaneidade")
        compare(filtro.texto,"teste novo")
        t.aoEsc()
        tryVerify(()=>!pilha().busy&&salvo===null)
    }
    function test_r8_troca_mudou_com_permissao() {
        abrir()
        verify(t.verSimultaneidade && !t.sync.ligado)
        n.sync = Object.assign(copia(n.sync), {ligado:true, enderecos:"caixa3", pendencias:2})
        t.escolherSecao("simultaneidade")
        compare(t.sync.pendencias,2,"a troca mudou antes de abrir")
        ir("caixas")
        compare(campo("Endereço dos outros caixas").texto,"caixa3")
        editar("Endereço dos outros caixas","caixa5")
        ir("loja")
        n.sync.pendencias = 1
        t.escolherSecao("simultaneidade")
        compare(t.sync.pendencias,1)
        compare(campo("Endereço dos outros caixas").texto,"caixa5")
        verify(t.alterado)
    }
    function test_r8_backup_expira_data() {
        return [{tag:"parado"},{tag:"com alteração",editou:true},{tag:"fazendo cópia",ocupado:true},
                {tag:"restauração",pergunta:true},{tag:"restauração com edição",pergunta:true,editou:true}]
    }
    function test_r8_backup_expira(d) {
        w.estado=Object.assign({},w.estado,{usuario:{id:"u2",nome:"Bia",gerente:false}})
        let pode=true
        Api.respostas.permissao = p=>({ok:true,dados:{pode:!["backup","simultaneidade"].includes(p.acao)||pode}})
        n.backup.ocupado=!!d.ocupado
        abrir("backup")
        compare(campo("Horário do backup").texto, "18:00")
        if(d.editou) editar("Horário do backup","19:45")
        if(d.pergunta) {
            const secao = procurar(t, i => i.pedirSenhaDe !== undefined)
            secao.perguntarRestaurar({quando:"ontem"})
            tryVerify(()=>!!botaoDaPergunta("Continuar"))
        }
        Api.chamados=[]
        if(d.ocupado) {
            tryVerify(()=>Api.chamados.some(p=>p.cmd==="backup_ler"),3200)
            verify(Api.chamados.filter(p=>p.cmd==="backup_ler").every(p=>p.dados?.semRenovar===true),"a consulta automática renovou a senha")
        }
        pode=false
        Api.conferirConsultas()
        tryCompare(t,"verBackup",false,2100)
        if(d.pergunta) {
            tryVerify(()=>!botaoDaPergunta("Continuar"),1600,"a pergunta da restauração ficou aberta")
            verify(!Api.chamados.some(p=>p.cmd==="backup_restaurar"))
        }
        compare(t.secao,"loja")
        verify(!naTela(i=>i.rotulo==="Horário do backup"))
        compare(n.backup.hora,"18:00")
        Api.chamados=[]
        t.escolherSecao("backup")
        esperarSenha()
        verify(!Api.chamados.some(p=>p.cmd==="backup_ler"))
        desistir()
        compare(t.secao,"loja")
        pode=true
        ir("backup")
        compare(campo("Horário do backup").texto,d.editou?"19:45":"18:00")
        compare(gravados(),"")
    }
    function test_r8_historico_expira() {
        w.estado = Object.assign({},w.estado,{usuario:{id:"u2",nome:"Bia",gerente:false}})
        let pode = true
        Api.respostas.permissao = d => ({ok:true,dados:{pode:d.acao!=="simultaneidade"||pode}})
        Api.respostas.auditoria_listar = () => ({ok:true,dados:[{quando:"hoje",quem:"Ana",oQue:"Ajustou",detalhes:[]}]})
        abrir("historico")
        compare(t.auditoria.length,1)
        pode = false
        Api.chamados = []
        Api.conferirConsultas()
        tryCompare(t,"verSimultaneidade",false,2500)
        compare(t.secao,"loja")
        compare(t.auditoria.length,0)
        compare(t.historicoTroca,null)
        verify(t.completo && pilha().currentItem===t)
        verify(Api.chamados.some(p=>p.cmd==="permissao" && p.dados.acao==="simultaneidade" && p.dados.semRenovar))
        for (const alvo of ["historico","caixas","simultaneidade"]) {
            t.escolherSecao(alvo)
            esperarSenha()
            compare(t.secao,"loja")
            desistir()
        }
        verify(!Api.chamados.some(c=>["auditoria_listar","troca_historico"].includes(c.cmd)))
    }
    function test_d2_simultaneidade_com_a_loja_mudada() {
        abrir()
        editar("Nome da loja", "Loja Nova")
        n.conflitos = [conflito(1, "Peça", {texto: "chegou agora"})]
        t.escolherSecao("simultaneidade")
        compare(t.secao, "historico")
        verify(!naTela(i => i.text === "chegou agora"), "Duplicatas não fica nas configurações")
        ir("loja")
        compare(campo("Nome da loja").texto, "Loja Nova", "abrir a Simultaneidade apagou a Loja")
    }

    // A troca de dados mudou depois que a loja foi liberada: a Simultaneidade mostra a de agora.
    function test_d2_simultaneidade_rele_a_troca_data() { return [{tag: "sem mexer"}, {tag: "com o endereço por salvar", digitado: "caixa7"}] }
    function test_d2_simultaneidade_rele_a_troca(d) {
        abrirComSenhaDaLoja()
        compare(t.completo, true)
        if (d.digitado) {
            // A pessoa já esteve em Caixas e deixou o endereço por salvar.
            t.secao = "caixas"
            editar("Endereço dos outros caixas", d.digitado)
            t.secao = "loja"
        }
        n.sync = Object.assign(copia(n.sync), {ligado: true, enderecos: "caixa2", pendencias: 4})
        t.escolherSecao("simultaneidade")
        digitarSenha("certa")
        tryCompare(t, "verSimultaneidade", true)
        compare(t.sync.pendencias, 4, "SITUACAO_VELHA")
        ir("caixas")
        compare(campo("Endereço dos outros caixas").texto, d.digitado || "caixa2")
        compare(t.secoesMudadas().join(), d.digitado ? "caixas" : "")
    }

    // ---------------------------------------------------------------- D3
    function test_d3_backup_por_salvar() {
        abrir("backup")
        verify(!t.alterado)
        editar("Horário do backup", "19:45")
        verify(t.alterado, "ajuste de Backup mudado e a tela não diz Não salvo")
        // Ir a outra parte e voltar não perde o digitado; a situação é relida.
        ir("loja")
        verify(t.alterado)
        n.backup.situacao.ultimo = new Date().toISOString()
        ir("backup")
        compare(campo("Horário do backup").texto, "19:45", "trocar de parte apagou o ajuste")
        verify(naTela(i => String(i.text).indexOf("Último backup hoje") === 0), "a situação ficou velha")
        // Desfeito à mão, não falta salvar nada.
        editar("Horário do backup", "18:00")
        verify(!t.alterado)
        editar("Horário do backup", "19:45")
        w.retornar(true)
        tryVerify(() => pergunta() !== null, 2000, "a saída não perguntou")
        compare(pilha().currentItem, t)
        passar(250)
        botaoDaPergunta("Descartar").clicked()
        tryVerify(() => pilha().currentItem !== t)
        compare(gravados(), "")
    }
    // Sem nada por salvar, o Backup sai da memória como antes; e a senha digitada para restaurar nunca espera fora de vista.
    function test_d3_backup_fora_de_vista() {
        abrir("backup")
        const secao = () => procurar(t, i => i.pedirSenhaDe !== undefined)
        verify(secao())
        ir("loja")
        compare(secao(), null)
        ir("backup")
        editar("Horário do backup", "19:45")
        secao().pedirSenhaDe = {quando: "ontem"}
        editar("Senha de um gerente ou código de recuperação", "segredo1")
        ir("loja")
        compare(secao().pedirSenhaDe, null)
        compare(procurar(secao(), i => i.senha === true && i.texto !== undefined).texto, "")
        // Desfeita a mudança, volta a sair da memória.
        ir("backup")
        editar("Horário do backup", "18:00")
        ir("loja")
        compare(secao(), null)
    }

    // ---------------------------------------------------------------- D4
    function mudarTudo() {
        abrir()
        ir("backup"); editar("Horário do backup", "19:45")
        ir("caixas"); editar("Endereço dos outros caixas", "caixa2")
        ir("gerente"); marcar("Dar desconto")
        ir("vendas"); editar("Vale por", "15")
        ir("sobre")
    }
    function test_d4_salvar_da_pergunta() {
        mudarTudo()
        sairESalvar()
        compare(gravados(), "config_salvar,gerente_salvar,sync_salvar,backup_salvar")
        verify(!t.alterado, "ainda falta salvar")
        compare([n.config.orcamentoValidade, n.permissoes.acoes[0].soGerente, n.sync.enderecos, n.backup.hora].join(), "15,false,caixa2,19:45")
        verify(avisos().indexOf("Falta salvar") < 0, avisos())
    }
    function test_d4_recusada_para_nela_data() {
        return [
            {tag: "loja", cmd: "config_salvar", r: {campo: "orcamentoValidade", erro: "Use de 1 a 365."}, secao: "vendas",
             gravou: "config_salvar", falta: "Vendas, Gerente, Caixas e Backup", campo: "Vale por"},
            {tag: "gerente", cmd: "gerente_salvar", r: {erro: "Tente salvar de novo."}, secao: "gerente",
             gravou: "config_salvar,gerente_salvar", falta: "Gerente, Caixas e Backup"},
            {tag: "caixas", cmd: "sync_salvar", r: {campo: "enderecos", erro: "Endereço errado."}, secao: "caixas",
             gravou: "config_salvar,gerente_salvar,sync_salvar", falta: "Caixas e Backup", campo: "Endereço dos outros caixas"},
            {tag: "backup", cmd: "backup_salvar", r: {campo: "hora", erro: "Escreva o horário assim: 18:00."}, secao: "backup",
             gravou: "config_salvar,gerente_salvar,sync_salvar,backup_salvar", falta: "", campo: "Horário do backup"}
        ]
    }
    function test_d4_recusada_para_nela(d) {
        mudarTudo()
        n.recusas[d.cmd] = d.r
        sairESalvar()
        compare(gravados(), d.gravou)
        compare(t.secao, d.secao)
        verify(t.alterado)
        if (d.campo) {
            compare(campo(d.campo).erro, d.r.erro)
            tryVerify(() => dentroDaVista(campo(d.campo)), 3000, "o erro acendeu fora da vista")
        } else
            disse(d.r.erro)
        if (d.falta)
            disse("Falta salvar: " + d.falta + ".")
        // Nada do que falta se perdeu: aceita a recusada, o resto se grava.
        n.recusas = ({})
        sairESalvar()
        verify(!t.alterado)
        compare([n.config.orcamentoValidade, n.permissoes.acoes[0].soGerente, n.sync.enderecos, n.backup.hora].join(), "15,false,caixa2,19:45")
    }
    // Quem não é gerente grava só o que é deste computador: recusado, para ali.
    function test_d4_recusado_neste_computador() {
        abrirComSenhaDaLoja()
        editar("Nome deste computador", "Balcão")
        t.escolherSecao("backup")
        digitarSenha("certa")
        tryCompare(t, "secao", "backup")
        editar("Horário do backup", "19:45")
        n.recusas.config_salvar = {erro: "Tente salvar de novo."}
        sairESalvar()
        compare(gravados(), "config_salvar")
        compare(t.secao, "loja")
        disse("Tente salvar de novo.")
        disse("Falta salvar: Loja e Backup.")
        compare(n.config.caixa, "Caixa 1")
        compare(n.backup.hora, "18:00")
    }
    // Loja da Beta: mudar o que só o gerente pode fazer pede a senha, mesmo com o gerente na tela.
    function pedirSenhaNoGerente() {
        Api.respostas.gerente_salvar = d => {
            if (d.senha !== "certa")
                return {ok: false, campo: "senha", erro: d.senha ? "A senha não confere." : "Digite a senha do gerente para salvar."}
            n.permissoes.acoes.forEach(a => a.soGerente = d.acoes[a.id])
            return {ok: true, dados: copia(n.permissoes)}
        }
    }
    function campoDaSenha() { return naJanelinha(i => i.senha === true && i.texto !== undefined) }
    function esperarSenha() {
        tryVerify(() => campoDaSenha() !== null, 3000, "não pediu a senha")
        passar(250)
    }
    function digitarSenha(texto) {
        esperarSenha()
        const c = campoDaSenha()
        c.texto = texto
        c.confirmado()
    }
    function desistir() {
        keyClick(Qt.Key_Escape)
        tryVerify(() => w.janelinhasAbertas.length === 0, 2000, "a janelinha não fechou")
        wait(50)
    }
    function test_d4_desiste_da_senha_data() {
        return [{tag: "logo", antes: []}, {tag: "depois de errar", antes: ["errada"]}]
    }
    function test_d4_desiste_da_senha(d) {
        pedirSenhaNoGerente()
        mudarTudo()
        sairESalvar()
        for (const s of d.antes) {
            digitarSenha(s)
            tryVerify(() => campoDaSenha() !== null && campoDaSenha().erro === "A senha não confere.", 2000, "não voltou para tentar de novo")
        }
        verify(avisos().indexOf("Falta salvar") < 0, "a senha ainda está na tela, e já disse: " + avisos())
        esperarSenha()
        desistir()
        compare(n.config.orcamentoValidade, "15")
        compare([n.permissoes.acoes[0].soGerente, n.sync.enderecos, n.backup.hora].join(), "true,,18:00")
        compare(t.secao, "gerente", "a parte que ficou por salvar não apareceu")
        disse("Falta salvar: Gerente, Caixas e Backup. Confira e toque em Salvar (F2).")
        verify(t.alterado)
        sairESalvar()
        digitarSenha("certa")
        tryVerify(() => !t.alterado, 3000, "não gravou o resto: " + avisos())
        compare([n.permissoes.acoes[0].soGerente, n.sync.enderecos, n.backup.hora].join(), "false,caixa2,19:45")
    }
    // Confirmar fecha a janelinha, e isso não é desistir: segue até o fim, sem recado do que falta.
    function test_d4_confirma_a_senha() {
        pedirSenhaNoGerente()
        mudarTudo()
        sairESalvar()
        digitarSenha("errada")
        tryVerify(() => campoDaSenha() !== null && campoDaSenha().erro === "A senha não confere.", 2000)
        digitarSenha("certa")
        tryVerify(() => !t.alterado, 3000, "não gravou o resto: " + avisos())
        compare(gravados(), "config_salvar,gerente_salvar,gerente_salvar,gerente_salvar,sync_salvar,backup_salvar")
        compare(t.secao, "sobre")
        verify(avisos().indexOf("Falta salvar") < 0, "confirmada a senha, disse que falta: " + avisos())
    }
    // Vendas e Impressão são da loja: uma gravação só, com as duas dentro.
    function test_d4_duas_partes_da_loja_uma_gravacao() {
        abrir()
        ir("vendas"); editar("Vale por", "15")
        ir("impressao"); marcar("Imprimir direto na impressora padrão (sem abrir o PDF antes)")
        ir("backup"); editar("Horário do backup", "19:45")
        compare(t.secoesMudadas().join(), "vendas,impressao,backup")
        sairESalvar()
        compare(gravados(), "config_salvar,backup_salvar", "A_LOJA_DUAS_VEZES")
        compare([n.config.orcamentoValidade, n.config.imprimirDireto, n.backup.hora].join(), "15,true,19:45")
    }
    // Quem não é gerente e fecha a senha: o que falta salvar está à vista, e não na fila, atrás do erro.
    readonly property string soGerente: "Só o gerente pode mudar isto."
    function test_d4_operador_fecha_a_senha_data() {
        return [{tag: "loja", grava: "config_salvar", mudar: () => editar("Nome da loja", "Loja Nova"), nome: "Loja"},
                {tag: "caixas", grava: "sync_salvar", mudar: () => editar("Endereço dos outros caixas", "caixa2"), nome: "Caixas"},
                {tag: "backup", grava: "backup_salvar", mudar: () => editar("Horário do backup", "19:45"), nome: "Backup"}]
    }
    function test_d4_operador_fecha_a_senha(d) {
        abrir(); t.verSimultaneidade = true; t.verBackup = true
        w.estado = {usuario: {id: "u2", nome: "Beto", gerente: false}, loja: "Loja", caixa: "Caixa 1"}
        ir(d.tag); d.mudar()
        for (const outra of [false, true]) {
            if (outra) { ir("receber"); editar("Multa (uma vez)", "2"); ir(d.tag) }
            n.recusas = ({})
            n.recusas[d.grava] = {campo: "gerente", erro: soGerente}
            f2()
            tryVerify(() => w.janelinhasAbertas.length === 1, 2000, "não pediu a senha")
            passar(250)
            desistir()
            const a = avisoAVista()
            verify(a.indexOf("Falta salvar: ") === 0 && a.indexOf(d.nome) > 0 && (!outra || a.indexOf("Crediário") > 0), "ATRAS_DO_ERRO: à vista só há: " + a)
            verify(a.indexOf(soGerente) > 0, "o motivo sumiu: " + a)
            compare(avisos(), a, "um aviso só")
            verify(t.alterado)
            dispensar()
        }
    }
    // O erro que não é de um campo, sem nada mais por salvar, continua sozinho.
    function test_d4_erro_sem_campo() {
        abrir(); ir("backup"); editar("Horário do backup", "19:45")
        n.recusas.backup_salvar = {erro: "O disco está cheio."}
        f2()
        compare(avisos(), "O disco está cheio.")
        ir("vendas"); editar("Vale por", "15"); ir("backup")
        dispensar()
        f2()
        compare(avisos(), "Falta salvar: Vendas e Backup. Confira e toque em Salvar (F2).\\nO disco está cheio.")
    }
    // Só o Gerente por salvar, com a pessoa em outra parte: nenhum erro explica a parada, então o recado explica.
    function test_d4_desiste_da_senha_so_o_gerente() {
        pedirSenhaNoGerente()
        abrir()
        ir("gerente"); marcar("Dar desconto")
        ir("sobre")
        sairESalvar()
        esperarSenha()
        desistir()
        compare(t.secao, "gerente")
        disse("Falta salvar: Gerente. Confira e toque em Salvar (F2).")
        // Pelo F2, com outra parte por salvar, também.
        ir("loja"); editar("Nome da loja", "Loja Nova")
        ir("gerente")
        f2()
        esperarSenha()
        desistir()
        compare(t.secao, "gerente")
        disse("Falta salvar: Loja e Gerente. Confira e toque em Salvar (F2).")
        compare(n.config.loja, "Loja")
    }
    // O lucro sugerido mudado abre a prévia dos preços antes de gravar a Loja.
    function mudarLucroEBackup() {
        w.estado = Object.assign({}, w.estado, {usuario:{id:"u2",nome:"Bia",gerente:false}})
        n.config.verLucro = true
        n.config.tabelas = [{numero: 1, nome: "Revenda", lucroPadrao: "10", lucroServico: ""}]
        n.precisaConfirmar = true
        Api.respostas.precos_previa = () => ({ok: true, dados: {precisaConfirmar: n.precisaConfirmar, previa: "p" + (++n.previas), lucros: [], mudancas: [],
            precosNovos: 1, pecasComPrecoNovo: 1, alcancadas: 1,
            deFora: {mudadasAMao: 0, precoAberto: 0, semCusto: 0, juntadas: 0, apagadas: 0, acimaDoLimite: 0}}})
        n.previas = 0
        Api.respostas.gerente_liberar = d => ({ok: d.senha === "certa", erro: "A senha não confere.", dados: {}})
        abrir()
        ir("backup"); editar("Horário do backup", "19:45")
        ir("vendas")
        lucro().texto = "20"
        t.conferirAlteracao()
        ir("sobre")
    }
    function lucro() { return procurar(t, i => i.nomeTexto !== undefined && i.campoDoLucro !== undefined).campoDoLucro("lucroPadrao") }
    function confirmarPrevia() { return naJanelinha(i => i.objectName === "confirmarPrecos") }
    function esperarPrevia() {
        tryVerify(() => confirmarPrevia() !== null, 3000, "a prévia não abriu")
        passar(250)
        compare(w.contextoOlho.tela, "configuracoes/tabelas")
        compare(w.contextoOlho.grupos, ["resultados"])
        verify(!Tema.ocultarGrupo("resultados"))
    }
    function ficouPorSalvar() {
        compare(gravados(), "")
        compare(lucro().texto, "20", "perdeu o lucro digitado")
        compare(t.secao, "vendas")
        disse("Falta salvar: Vendas e Backup. Confira e toque em Salvar (F2).")
        verify(t.alterado)
    }
    function test_d4_desiste_da_previa_dos_precos() {
        mudarLucroEBackup()
        sairESalvar()
        esperarPrevia()
        verify(avisos().indexOf("Falta salvar") < 0, avisos())
        desistir()
        ficouPorSalvar()
    }
    // Desistir só da senha volta à prévia, sem recado; confirmada, segue até o Backup.
    function test_d4_confirma_a_previa_dos_precos() {
        mudarLucroEBackup()
        sairESalvar()
        esperarPrevia()
        confirmarPrevia().clicked()
        esperarSenha()
        keyClick(Qt.Key_Escape)
        tryVerify(() => campoDaSenha() === null)
        verify(confirmarPrevia() !== null, "desistir da senha fechou a prévia")
        confirmarPrevia().clicked()
        digitarSenha("certa")
        tryVerify(() => !t.alterado, 3000, "não gravou o resto: " + avisos())
        compare(gravados(), "config_salvar,backup_salvar")
        compare(n.backup.hora, "19:45")
        compare(t.secao, "sobre")
        compare(w.contextoOlho.grupos, [], "T121_PREVIA_MANTEVE_RESULTADOS_NO_SOBRE")
        verify(avisos().indexOf("Falta salvar") < 0, "confirmada, disse que falta: " + avisos())
    }
    // Os preços mudaram depois da conferência: nada foi gravado, a prévia volta, e fechá-la também diz o que falta.
    function test_d4_previa_vencida_e_fechada() {
        mudarLucroEBackup()
        const grava = Api.respostas.config_salvar
        Api.respostas.config_salvar = d => d.previaPrecos === "p1" ? {ok: false, campo: "previaPrecos", erro: "Os preços mudaram. Confira de novo."} : grava(d)
        sairESalvar()
        esperarPrevia()
        confirmarPrevia().clicked()
        digitarSenha("certa")
        tryVerify(() => naJanelinha(i => i.text === "Os preços mudaram. Confira de novo.") !== null, 3000, "a prévia não voltou")
        verify(avisos().indexOf("Falta salvar") < 0, avisos())
        passar(250)
        desistir()
        compare(gravados(), "config_salvar")
        Api.chamados = []
        ficouPorSalvar()
    }
    // A prévia que nem abre, ou que o olho fecha, também não some com o resto.
    function test_d4_auditar_so_previa_exibida_data() {
        return [{tag:"falha"}, {tag:"sem mudanças"}, {tag:"com prévia"}]
    }
    function test_d4_auditar_so_previa_exibida(d) {
        mudarLucroEBackup()
        compare(t.secao, "sobre")
        let recebeuResposta = false
        const exibicoes = []
        Api.respostas.olho_privacidade = p => {
            if (p.operacao === "mostrar" && p.tela === "configuracoes/tabelas" && p.grupos.includes("resultados"))
                exibicoes.push(recebeuResposta)
            return {ok:true, dados:{protegidos:["resultados"], liberados:p.grupos || [], autorizado:true}}
        }
        // Autorização visual válida nesta abertura, sem ter mostrado as tabelas.
        Tema.oculto = true
        Tema.trocarOlho()
        w.conferirOlho(false)
        verify(!Tema.oculto && !Tema.protegidos, "T121_AUTORIZACAO_VISUAL_DA_PROVA " + [Tema.oculto, Tema.protegidos, Tema.geracaoOlho])
        const previa = Api.respostas.precos_previa
        n.precisaConfirmar = d.tag !== "sem mudanças"
        Api.respostas.precos_previa = p => {
            recebeuResposta = true
            return d.tag === "falha" ? {ok:false, erro:"Falha de teste"} : previa(p)
        }
        sairESalvar()
        verify(recebeuResposta, "T121_PREVIA_ESPERADA")
        if (d.tag === "com prévia") {
            esperarPrevia()
            verify(exibicoes.length > 0 && exibicoes.every(pronta => pronta), "T121_AUDITOU_ANTES_DA_PREVIA")
            desistir()
        } else {
            compare(confirmarPrevia(), null)
            compare(exibicoes.length, 0, "T121_AUDITOU_SEM_PREVIA")
        }
    }
    function test_d4_previa_exige_revelacao() {
        mudarLucroEBackup()
        compare(w.contextoOlho.grupos, [])
        Api.respostas.olho_privacidade = p => ({ok:true, dados:{protegidos:["resultados"], liberados:[], autorizado:false}})
        w.conferirOlho(false)
        sairESalvar()
        disse("toque antes em “Mostrar valores”")
        compare(n.previas, 0)
        compare(confirmarPrevia(), null)
        ficouPorSalvar()
    }
    function test_d4_previa_que_nao_abre_data() {
        return [{tag: "olho fechado antes"}, {tag: "olho fechado na espera"}, {tag: "olho fechado com ela aberta"}, {tag: "outro caixa mudou a tabela"}]
    }
    function test_d4_previa_que_nao_abre(d) {
        mudarLucroEBackup()
        if (d.tag === "olho fechado antes") {
            Tema.oculto = true
            sairESalvar()
            disse("toque antes em “Mostrar valores”")
        } else if (d.tag === "olho fechado na espera") {
            const previa = Api.respostas.precos_previa
            Api.respostas.precos_previa = p => { Tema.oculto = true; return previa(p) }
            sairESalvar()
            compare(n.previas, 1, "T121_PREVIA_NAO_FOI_CONSULTADA")
        } else if (d.tag === "olho fechado com ela aberta") {
            sairESalvar()
            esperarPrevia()
            Tema.oculto = true
        } else {
            // O lucro que a pessoa digitou fica; o de serviços, em que ela não mexeu, passa ao de agora.
            n.config.tabelas[0].lucroServico = "30"
            sairESalvar()
            disse("As tabelas de preço mudaram em outro caixa.")
        }
        wait(100)
        compare(confirmarPrevia(), null)
        Tema.oculto = false
        ficouPorSalvar()
    }
    // O que nem chega ao núcleo (falta o nome do computador) também para na Loja e diz o que falta.
    function test_d4_falta_preencher() {
        abrir()
        editar("Nome deste computador", "")
        ir("backup"); editar("Horário do backup", "19:45")
        sairESalvar()
        compare(gravados(), "")
        compare(t.secao, "loja")
        compare(campo("Nome deste computador").erro, "Informe o nome deste computador.")
        disse("Falta salvar: Loja e Backup.")
        editar("Nome deste computador", "Balcão")
        sairESalvar()
        verify(!t.alterado)
        compare([n.config.caixa, n.backup.hora].join(), "Balcão,19:45")
    }

    // ---------------------------------------------------------------- D5
    function guiaDaTela() { return procurar(w.contentItem, i => i.pecas !== undefined && i.pedacosVeu !== undefined) }
    function acesos() { return guiaDaTela().pecas.filter(p => p && p.visible) }
    // Só os botões estão acesos, e são os da diferença que diz este texto.
    function acesoEm(texto) {
        const l = acesos()
        if (l.length !== 1 || !procurar(l[0], i => i.visible && i.text === "Deixar como está" || String(i.text).indexOf("Fica em") === 0))
            return false
        return procurar(l[0], i => i.text === texto) === null && procurar(l[0].parent, i => i.text === texto) !== null
    }
    function rolagemDaTela() { return procurar(t, i => i.contentY !== undefined && i.visible && i.contentHeight > 0 && i.height > 100) }
    function dentroDaVista(item) {
        const r = rolagemDaTela()
        const y = item.mapToItem(r, 0, 0).y
        return y >= 0 && y + item.height <= r.height
    }
    function comecarDisputa() {
        w.guiar("requisito:pecas.disputa", "")
        tryVerify(() => pilha().currentItem.objectName === "duplicatasXml")
        t = pilha().currentItem
    }
    function test_d5_uma_por_vez_pula_volta_e_retoma() {
        n.conflitos=[conflito(43,"Peça",{texto:"Primeira"}),conflito(45,"Peça",{texto:"Segunda"}),conflito(47,"Peça",{texto:"Terceira"})]
        let salvo=null
        Api.respostas.lembranca_ler=()=>({ok:true,dados:{de:"caixa",estado:salvo}})
        Api.respostas.lembranca_guardar=d=>{salvo=d.estado; return {ok:true,dados:{guardado:true}}}
        const abrir=()=>{
            w.abrir("TelaDuplicatas",{})
            tryVerify(()=>pilha().currentItem.objectName==="duplicatasXml" && !pilha().busy)
            t=pilha().currentItem
        }
        const tocar=texto=>{tryVerify(()=>!!naTela(i=>i.text===texto),1500,texto);naTela(i=>i.text===texto).clicked()}
        abrir()
        tocar("Conferir uma por vez")
        tryVerify(()=>!!naTela(i=>i.text==="Primeira") && !naTela(i=>i.text==="Segunda"))
        tocar("Pular")
        tryVerify(()=>!!naTela(i=>i.text==="Segunda"))
        tocar("Anterior")
        tryVerify(()=>!!naTela(i=>i.text==="Primeira"))
        tocar("Pular")
        t.aoEsc()
        tryVerify(()=>pilha().currentItem!==t && !pilha().busy)
        verify(!!salvo && !JSON.stringify(salvo).includes("Segunda"))
        n.conflitos.unshift(conflito(49,"Peça",{texto:"Outra"}))
        abrir()
        tryVerify(()=>!!naTela(i=>i.text==="Segunda") && !naTela(i=>i.text==="Outra"))
        verify(!n.conflitos.some(c=>c.resolvido))
        tocar("Deixar como está")
        tryVerify(()=>!!naTela(i=>i.text==="Terceira"))
        compare(n.conflitos.filter(c=>c.resolvido).length,1)
        tocar("Ver lista")
        tryVerify(()=>!!naTela(i=>i.text==="Outra") && !!naTela(i=>i.text==="Primeira"))
    }
    function test_d5_luz_acompanha_o_cartao() {
        const grupo = id => ({codigo:id,tipo:"interno",pecas:[{id:id+"1",nome:"Um"},{id:id+"2",nome:"Dois"}]})
        Api.respostas.codigos_situacao=()=>({ok:true,dados:{bloqueio:null,minhas:[],cruzadas:[],repetidos:[grupo("KK1"),grupo("KK2")],
            juntadas:[],esperando:[],pessoasEsperando:[],pessoasRepetidas:[],proximoCodigo:"CSINTETICO-0001"}})
        w.abrir("TelaDuplicatas",{})
        tryVerify(()=>pilha().currentItem.objectName==="duplicatasXml" && !pilha().busy)
        t=pilha().currentItem
        naTela(i=>i.text==="Conferir uma por vez").clicked()
        const g=guiaDaTela()
        tryVerify(()=>g.opacidadeDestaque > 0.9,2500)
        const acendeu = cod => {
            const titulo = naTela(i=>i.text==="Código "+cod)
            if (!titulo) return false
            const y=titulo.mapToItem(g,0,0).y
            return y>=g.area.y && y+titulo.height<=g.area.y+g.area.height
        }
        tryVerify(()=>acendeu("KK1"),1000,"a luz ficou fora do cartão")
        naTela(i=>i.text==="Pular").clicked()
        tryVerify(()=>acendeu("KK2"),1200)
    }
    function test_d5_codigos_sem_distribuidor_data() { return [{tag:"loja antiga",pecas:2},{tag:"loja nova",pecas:0}] }
    function test_d5_codigos_sem_distribuidor(d) {
        Api.respostas.codigos_situacao=()=>({ok:true,dados:{bloqueio:null,repetidos:[],juntadas:[],
            esperando:[],pessoasEsperando:[],pessoasRepetidas:[],proximoCodigo:"CSINTETICO-0001",
            inventario:{pecas:d.pecas,maior:1,acimaDoLimite:0,comLetras:1,foraDoPadrao:0,repetidos:0,pecasRepetidas:0}}})
        w.abrir("TelaDuplicatas",{})
        tryVerify(()=>pilha().currentItem.objectName==="duplicatasXml" && !pilha().busy)
        t=pilha().currentItem
        verify(!naTela(i=>String(i.text).includes("distribuir as faixas")))
        verify(!naTela(i=>String(i.text).includes("faixas começaram")))
        verify(!!naTela(i=>String(i.text).includes("CSINTETICO-0001")))
        // A primeira conferência de uma loja nova não tem o que mostrar.
        compare(!!naTela(i=>String(i.text).startsWith("Na primeira conferência")),d.pecas>0)
    }
    function test_tro06_lote_so_dos_cadastros() {
        n.conflitos=[conflito(1,"Peça",{podeManterEmLote:true}),conflito(2,"Cliente",{podeManterEmLote:true}),
                     conflito(3,"Compra",{podeManterEmLote:false,podeUsar:false,tipo:"lancamento"})]
        let chamadas=0
        Api.respostas.conflitos_manter_todos=d=>{ compare(d.ids.join(","),"1,2");chamadas++;resolver(1);return resolver(2) }
        w.abrir("TelaDuplicatas",{})
        tryVerify(()=>pilha().currentItem.objectName==="duplicatasXml" && !pilha().busy)
        t=pilha().currentItem
        verify(!naTela(i=>i.text==="Deixar todas como estão"))
        naTela(i=>i.text==="Manter cadastros e resumos (2)").clicked()
        tryVerify(()=>chamadas===1)
        tryVerify(()=>t.conflitos.filter(c=>!c.resolvido).length===1)
        verify(!naTela(i=>String(i.text).startsWith("Manter cadastros e resumos")))
        verify(!!naTela(i=>i.text==="Entendi"))
    }
    function test_tro04_devolver_diferenca_data() {
        return [{tag:"pix",nome:"Pix ou cartão"},{tag:"dinheiro",nome:"Dinheiro"},{tag:"vale",nome:"Vale-troca"}]
    }
    function test_tro04_devolver_diferenca(d) {
        n.conflitos=[conflito(7,"Entrega da ordem",{tipo:"ordem_a_mais",podeUsar:false,podeManterEmLote:false,
            acertoOrdem:{numero:3,valor:"0,01",versao:"versao3"}})]
        let pedido=null
        Api.respostas.conflito_compensar=dados=>{pedido=dados;return resolver(dados.id)}
        w.abrir("TelaDuplicatas",{})
        tryVerify(()=>pilha().currentItem.objectName==="duplicatasXml" && !pilha().busy)
        t=pilha().currentItem
        const b=naTela(i=>i.text===d.nome && i.clicked!==undefined)
        verify(!!b,"falta escolher como devolver")
        b.clicked()
        tryVerify(()=>!!botaoDaPergunta("Confirmar devolução"))
        verify(!!naJanelinha(i=>String(i.text).includes("R$ 0,01") && String(i.text).includes(d.nome)))
        compare(pedido,null)
        passar(250)
        botaoDaPergunta("Confirmar devolução").clicked()
        tryVerify(()=>pedido!==null)
        compare(pedido.id,7)
        compare(pedido.versao,"versao3")
        compare(pedido.operacao,d.tag)
        compare(pedido.confirmado,true)
    }
    function test_tro04_acerto_na_ficha_data() {
        return [{tag:"uma"},{tag:"repetida",acao:"estornar:a"},{tag:"perda",acao:"perda"},
                {tag:"tres",acao:"perda:c",tres:true},{tag:"opostas",acao:"estornar:a",reconferir:true},
                {tag:"vale usado",acao:"estornar:a",vale:true},
                {tag:"venda cancelada",acao:"estornar:a",cancelada:true}]
    }
    function test_tro04_acerto_na_ficha(d) {
        const ok = dados => ({ok:true,dados:dados})
        Api.respostas.os_abrir=ok({id:"o1",situacao:"entregue",atrasada:false,historico:[],numero:3,clienteId:"c",
            cliente:"Teste",telefone:"",placa:"",veiculo:"Teste",km:"",defeito:"",diagnostico:"",observacoes:"",
            previsao:"",descontoTexto:"",mecanicoId:"",criadoEm:"hoje",calculo:{itens:[],total:"0,00"},
            acertos:[{id:"a",forma:"pix",nomeForma:"Pix ou cartão",valor:"0,01",quando:"28/12/2026",quem:"Gerente de teste",caixa:"Um",situacao:"devolvido"}]})
        let pedido=null
        if(d.acao) {
            const f=Api.respostas.os_abrir.dados
            f.conferenciaAcertos={aviso:42,versao:"atual",valor:"0,01",quantidade:d.tres?3:2,reconferir:!!d.reconferir}
            f.acertos.push({id:"b",forma:"dinheiro",nomeForma:"Dinheiro",valor:"0,01",quando:"28/12/2026",quem:"Gerente de teste",caixa:"Dois",situacao:"devolvido"})
            if(d.vale) Object.assign(f.acertos[1],{forma:"vale",nomeForma:"Vale-troca",valeUsado:true})
            if(d.cancelada) Object.assign(f.acertos[1],{forma:"vale",nomeForma:"Vale-troca",usoCancelado:true})
            if(d.tres) f.acertos.push(Object.assign({},f.acertos[0],{id:"c",caixa:"Três"}))
            Api.respostas.conflito_compensar=p=>{pedido=p;return {ok:true,dados:[]}}
        }
        Api.respostas.mecanicos=ok([])
        w.abrir("TelaOrdem",{osId:"o1"})
        tryVerify(()=>String(pilha().currentItem).startsWith("TelaOrdem") && !pilha().busy)
        t=pilha().currentItem
        const linha=naTela(i=>i.objectName==="acertoDaOrdem")
        verify(!!linha,"o acerto deve ficar na própria ordem")
        for(const trecho of ["R$ 0,01","28/12/2026","Gerente de teste","Pix ou cartão"])
            verify(linha.text.includes(trecho))
        const perda=d.acao==="perda"||d.tres
        if(d.tres) verify(!naTela(i=>i.objectName==="confirmarPerda"),"não afirmar que foram só duas")
        const b=naTela(i=>i.objectName===(d.tres?"perdaAcerto_c":perda?"confirmarPerda":"estornarAcerto_a"))
        if(!d.acao) {verify(!b); return}
        if(d.vale) {
            verify(!!naTela(i=>String(i.text).includes("vale já foi usado")))
            verify(!naTela(i=>i.objectName==="estornarAcerto_b"))
            compare(pedido,null)
        }
        if(d.cancelada) {
            verify(!!naTela(i=>String(i.text).includes("venda cancelada")))
            verify(!!naTela(i=>i.objectName==="estornarAcerto_b"))
            compare(pedido,null)
        }
        if(d.reconferir) {
            verify(!!naTela(i=>String(i.text).includes("escolhas foram anuladas")
                          &&String(i.text).includes("Não devolva o dinheiro de novo")))
            compare(pedido,null)
        }
        verify(!!b,"conferir os dois acertos na ordem")
        b.clicked()
        const acao=perda?"Registrar perda":"Estornar devolução"
        tryVerify(()=>!!botaoDaPergunta(acao))
        verify(!!naJanelinha(i=>String(i.text).includes("R$ 0,01")))
        if(d.tres) verify(!!naJanelinha(i=>String(i.text).includes("Três")))
        compare(pedido,null)
        passar(250)
        botaoDaPergunta(acao).clicked()
        tryVerify(()=>!!pedido)
        compare(pedido.id,42)
        compare(pedido.operacao,d.acao)
        compare(pedido.versao,"atual")
        compare(pedido.confirmado,true)
    }
    function test_din12_conferir_gaveta_data() {
        return [{tag:"confirmar"},{tag:"autorização vencida",vencida:true},{tag:"consulta suspensa",suspensa:true}]
    }
    function test_din12_conferir_gaveta(caso) {
        n.conflitos=[conflito(8,"Estorno",{podeManterEmLote:false,podeUsar:false,tipo:"estorno_pagamento_repetido",
            entradasEstorno:[{id:"a",destino:"Primeiro",versao:"v1",estornar:"R$ 30,00 em Segundo"},
                             {id:"b",destino:"Segundo",versao:"v2",estornar:"R$ 30,00 em Primeiro"}]})]
        let pedido=null
        Api.respostas.conflito_compensar=d=>{pedido=d;return resolver(d.id)}
        w.abrir("TelaDuplicatas",{})
        tryVerify(()=>pilha().currentItem.objectName==="duplicatasXml" && !pilha().busy)
        t=pilha().currentItem
        const b=naTela(i=>i.text==="Entrou em Segundo" && i.clicked!==undefined)
        verify(!!b,"falta escolher a gaveta")
        b.clicked()
        tryVerify(()=>!!botaoDaPergunta("Estornar a outra entrada"))
        verify(!!naJanelinha(i=>String(i.text).includes("R$ 30,00 em Primeiro")))
        compare(pedido,null)
        if (caso.suspensa) {
            const consulta=findChild(t,"consultaComissaoDasDiferencas")
            consulta.liberada=true
            try {
                Api.consultasSuspensas=true
                let p=b
                while(p && p.opacity!==0) p=p.parent
                verify(!!p,"a lista deve ocultar a comissão enquanto a ponte está ocupada")
                compare(pedido,null)
            } finally {
                Api.consultasSuspensas=false
                consulta.liberada=false
                consulta.atualizar()
            }
            return
        }
        if (caso.vencida) {
            n.conflitos=[]
            findChild(t,"consultaComissaoDasDiferencas").atualizar()
            tryVerify(()=>!naJanelinha(i=>String(i.text).includes("R$ 30,00 em Primeiro")),1200)
            verify(!botaoDaPergunta("Estornar a outra entrada"))
            compare(pedido,null)
            return
        }
        passar(250)
        botaoDaPergunta("Estornar a outra entrada").clicked()
        tryVerify(()=>pedido!==null)
        compare(pedido.id,8)
        compare(pedido.operacao,"b")
        compare(pedido.versao,"v2")
        compare(pedido.confirmado,true)
    }
    function test_contas16_senha_antes_de_enviar_data() {
        return ["Entendi", "Deixar como está", "Manter cadastros e resumos (2)"].map(x => ({tag:x}))
    }
    function test_contas16_senha_antes_de_enviar(d) {
        n.gerente = false
        w.estado = Object.assign({}, w.estado, {usuario:{id:"bia", nome:"Bia", gerente:false}})
        const lote = d.tag.startsWith("Manter")
        const cmd = lote ? "conflitos_manter_todos" : "conflito_resolver"
        n.conflitos = [conflito(1, "Preço", {pedeSenha:true, versao:"v1"}),
                       conflito(2, "Nome", {pedeSenha:false}),
                       conflito(3, "Recebimento", {pedeSenha:true, podeUsar:false, podeManterEmLote:false, versao:"v3"})]
        const ordem = []
        let autorizado = null
        Api.respostas.gerente_liberar = p => {
            ordem.push(p.comando)
            autorizado = copia(p.dados)
            return {ok:true, dados:{}}
        }
        Api.respostas[cmd] = p => {
            ordem.push("gravou")
            compare(p, autorizado)
            return {ok:true, dados:[]}
        }
        w.abrir("TelaDuplicatas", {})
        tryVerify(() => pilha().currentItem.objectName === "duplicatasXml" && !pilha().busy)
        t = pilha().currentItem
        naTela(i => i.text === d.tag).clicked()
        if (d.tag === "Entendi") {
            tryVerify(() => botaoDaPergunta("Já conferi") !== null)
            passar(250)
            botaoDaPergunta("Já conferi").clicked()
        }
        compare(ordem.length, 0, "mandou antes da senha")
        esperarSenha()
        verify(w.janelinhasAbertas.some(j => j.noVao && j.titulo === "Senha do gerente"))
        digitarSenha("certa")
        tryCompare(ordem, "length", 2)
        compare(ordem.join(","), cmd + ",gravou")
        if (lote) compare(autorizado.ids.join(","), "1,2")
        else compare(autorizado.id, d.tag === "Entendi" ? 3 : 1)
    }
    function test_contas16_escolher_preco_e_desistir() {
        w.width = 1024
        w.height = 768
        n.gerente = false
        w.estado = Object.assign({}, w.estado, {usuario:{id:"bia", nome:"Bia", gerente:false}})
        n.conflitos = [conflito(1, "Preço", {pedeSenha:true, versao:"p1",
                           campos:[{nome:"Preço", ficou:"20,00", perdeu:"23,00"}]})]
        w.abrir("TelaDuplicatas", {})
        tryVerify(() => pilha().currentItem.objectName === "duplicatasXml" && !pilha().busy)
        t = pilha().currentItem
        t.resolverConflito(t.conflitos[0], true)
        tryVerify(() => botaoDaPergunta("Confirmar mudança") !== null)
        passar(250)
        botaoDaPergunta("Confirmar mudança").clicked()
        esperarSenha()
        desistir()
        verify(!Api.chamados.some(c => c.cmd === "conflito_resolver" || c.cmd === "gerente_liberar"))
        compare(t.conflitos[0].resolvido, "")
    }
    function test_contas16_caixa_mantem_telefone_sem_senha() {
        w.width = 800
        w.height = 600
        n.gerente = false
        w.estado = Object.assign({}, w.estado, {usuario:{id:"bia", nome:"Bia", gerente:false}})
        n.conflitos = [conflito(1, "Telefone", {pedeSenha:false, versao:"t1"})]
        w.abrir("TelaDuplicatas", {})
        tryVerify(() => pilha().currentItem.objectName === "duplicatasXml" && !pilha().busy)
        t = pilha().currentItem
        naTela(i => i.text === "Deixar como está").clicked()
        tryVerify(() => t.conflitos[0].resolvido === "resolvido")
        verify(!Api.chamados.some(c => c.cmd === "gerente_liberar"))
    }
    function test_tro06_dinheiro_confirmar_um_aviso() {
        n.conflitos=[conflito(3,"Pagamento",{podeManterEmLote:false,podeUsar:false,tipo:"pago_a_mais",versao:"v2"})]
        let pedido=null
        Api.respostas.conflito_resolver=d=>{pedido=d;return resolver(d.id)}
        w.abrir("TelaDuplicatas",{})
        tryVerify(()=>pilha().currentItem.objectName==="duplicatasXml" && !pilha().busy)
        t=pilha().currentItem
        naTela(i=>i.text==="Entendi").clicked()
        compare(pedido,null)
        tryVerify(()=>botaoDaPergunta("Já conferi")!==null)
        passar(250)
        botaoDaPergunta("Já conferi").clicked()
        tryVerify(()=>pedido!==null)
        compare(pedido.id,3)
        compare(pedido.usar,false)
        compare(pedido.confirmado,true)
        compare(pedido.versao,"v2")
    }
    function test_d5_compara_confirma_e_atualiza() {
        n.gerente=false
        w.estado=Object.assign({}, w.estado,{usuario:{id:"caixa",nome:"Bia",gerente:false}})
        n.conflitos=[conflito(21,"Peça",{versao:"v1",campos:[{nome:"Nome",ficou:"Antiga",perdeu:"Nova"}]})]
        let pedido=null
        Api.respostas.conflito_resolver=d=>{
            pedido=d
            n.conflitos[0].versao="v2"
            return {ok:false,campo:"versao",erro:"Mudou em outro caixa"}
        }
        w.abrir("TelaDuplicatas",{})
        tryVerify(()=>pilha().currentItem.objectName==="duplicatasXml" && !pilha().busy)
        t=pilha().currentItem
        naTela(i=>i.text==="Usar a do outro caixa").clicked()
        compare(pedido,null)
        tryVerify(()=>botaoDaPergunta("Confirmar mudança")!==null)
        tryVerify(()=>!!procurar(w.Overlay.overlay,i=>i.visible && String(i.text).includes("Antiga") && String(i.text).includes("Nova")))
        passar(250)
        botaoDaPergunta("Confirmar mudança").clicked()
        tryVerify(()=>pedido!==null)
        compare(pedido.versao,"v1")
        compare(pedido.confirmado,true)
        tryCompare(t,"conflitos",n.conflitos)
    }
    function test_pec03_documento_nao_oferece_trocar_codigo() {
        Api.respostas.codigos_situacao=()=>({ok:true,dados:{bloqueio:null,minhas:[],cruzadas:[],repetidos:[],
            juntadas:[],esperando:[],pessoasEsperando:[],pessoasRepetidas:[{tipo:"documento",codigo:"",
            pessoas:[{id:"a",nome:"Ficha A",papel:"cliente",caixa:"A"},{id:"b",nome:"Ficha B",papel:"fornecedor",caixa:"B"}]}]}})
        w.abrir("TelaDuplicatas",{orientar:true})
        tryVerify(()=>pilha().currentItem.objectName==="duplicatasXml" && !pilha().busy)
        t=pilha().currentItem
        tryVerify(()=>guiaDaTela().opacidadeDestaque>0.9)
        verify(!!naTela(i=>i.text==="Mesmo documento em mais de um cadastro"))
        verify(!!naTela(i=>i.objectName==="cadastroDuplicado_a" && i.recebeTrave))
        verify(!naTela(i=>i.text==="Dar código novo"))
    }

    function test_d5_luz_na_juncao_pendente() {
        Api.respostas.codigos_situacao=()=>({ok:true,dados:{bloqueio:null,minhas:[],cruzadas:[],repetidos:[],
            juntadas:[{id:"j",nome:"A",paraNome:"B",disputa:false,circulo:false,sobras:["estoque"]}],
            esperando:[],pessoasEsperando:[],pessoasRepetidas:[]}})
        w.abrir("TelaDuplicatas",{orientar:true})
        tryVerify(()=>pilha().currentItem.objectName==="duplicatasXml" && !pilha().busy)
        t=pilha().currentItem
        tryVerify(()=>guiaDaTela().opacidadeDestaque>0.9)
        compare(guiaDaTela().alvo.modelData?.id,"j")
    }
    function test_d5_disputa_uma_por_vez() {
        n.conflitos=[conflito(1,"Peça"),conflito(2,emDisputa,{texto:"Um"}),conflito(3,emDisputa,{texto:"Dois"})]
        comecarDisputa()
        tryVerify(()=>acesoEm("Um"),4000)
        verify(!naTela(i=>i.text==="Dois"))
        naTela(i=>i.text==="Pular").clicked()
        tryVerify(()=>acesoEm("Dois"),4000)
        naTela(i=>i.text==="Anterior").clicked()
        tryVerify(()=>acesoEm("Um"),4000)
        verify(!n.conflitos.some(c=>c.resolvido))
    }
    function test_d5_disputa_acende_e_volta() {
        // Dez diferenças comuns antes: a disputa nasce fora da vista.
        for (let i = 1; i <= 10; ++i)
            n.conflitos.push(conflito(i, "Peça"))
        n.conflitos.push(conflito(50, emDisputa, {texto: "resolvida antes", resolvido: "ok"}),
                         conflito(51, "Outro título", {disputaFornecedor:true,texto: "disputa um"}), conflito(52, emDisputa, {texto: "disputa dois"}))
        comecarDisputa()
        tryVerify(() => acesoEm("disputa um"), 4000, "a guia chegou e não acendeu a disputa")
        tryVerify(() => guiaDaTela().opacidadeDestaque > 0.9 && dentroDaVista(acesos()[0]), 3000, "os botões acesos ficaram fora da vista")
        const deixar = () => procurar(acesos()[0], i => i.visible && i.text === "Deixar como está").clicked()
        deixar()
        tryVerify(() => acesoEm("disputa dois"), 4000, "resolvida a primeira, a próxima não acendeu")
        compare(pilha().currentItem, t)
        deixar()
        tryVerify(() => pilha().currentItem !== t, 4000, "resolvida a última, não voltou")
    }
    function test_d5_duplicatas_sem_gerente_nao_libera_historico() {
        n.gerente = false
        w.estado = Object.assign({}, w.estado, {usuario:{id:"u2", nome:"Bia", gerente:false}})
        n.conflitos = [conflito(13, "Peça", {registroId:"peca",tabela:"produto"})]
        w.abrir("TelaDuplicatas", {})
        tryVerify(() => pilha().currentItem.objectName === "duplicatasXml" && !pilha().busy)
        t = pilha().currentItem
        const chamou = nome => Api.chamados.some(c => c.cmd === nome)
        verify(chamou("conflitos_listar") && !chamou("config_ler"))
        naTela(i => i.text === "Ver no histórico").clicked()
        tryVerify(() => !!campoDaSenha())
        verify(!chamou("auditoria_listar"))
        verify(!Api.chamados.some(c=>c.cmd==="lembranca_ler"&&c.dados.tela==="busca/TelaConfiguracoes"))
        keyClick(Qt.Key_Escape)
        tryVerify(() => !campoDaSenha())
        compare(pilha().currentItem,t)
        compare(w.estado.usuario.id,"u2")
    }
    function test_d5_duplicatas_volta_da_consulta_ao_mesmo_cartao() {
        n.conflitos = [conflito(13,"Peça",{registroId:"peca",tabela:"produto"})]
        Api.respostas.auditoria_listar = () => ({ok:true,dados:[{
            entidade:"produto",entidadeId:"peca",quando:"12/12",usuario:"Ana",caixa:"Caixa 1",
            descricao:"Ficha conferida",detalhes:[],acao:"produto.salvar"}]})
        w.abrir("TelaDuplicatas", {})
        tryVerify(() => pilha().currentItem.objectName === "duplicatasXml" && !pilha().busy)
        t = pilha().currentItem
        naTela(i => i.text === "Ver no histórico").clicked()
        tryVerify(() => pilha().currentItem.secao === "historico" && !pilha().busy)
        compare(pilha().currentItem.filtroRegistro.id,"peca")
        pilha().currentItem.aoEsc()
        tryVerify(() => pilha().currentItem === t && !pilha().busy)
        tryCompare(t,"alvo","")
        compare(t.conflitos[0].id,13)
    }
    function test_d5_fica_em_tambem_volta() {
        n.conflitos = [conflito(1, "Junção em disputa", {juncao: {produtoId: "d", opcoes: [{id: "a", nome: "Peça A"}, {id: "b", nome: "Peça B"}]}}),
                       conflito(2, emDisputa, {texto: "disputa um"})]
        // Como no núcleo: escolhida a junção, as duas ligações levam à mesma peça e a disputa do código acaba.
        Api.respostas.produto_juncao_escolher = () => { resolver(1); return resolver(2) }
        comecarDisputa()
        tryVerify(() => acesoEm("disputa um"), 4000)
        naTela(i => i.text === "Ver lista").clicked()
        naTela(i => i.text === "Fica em Peça B").clicked()
        tryVerify(() => pilha().currentItem !== t, 4000, "\\"Fica em…\\" não encerrou a guia")
    }
    // Fechadas as disputas por outro caminho, a guia também volta.
    function test_d5_deixar_todas_tambem_volta() {
        n.conflitos = [conflito(1, "Peça"), conflito(2, "Peça"), conflito(3, emDisputa, {texto: "disputa um"})]
        Api.respostas.conflitos_manter_todos = () => { n.conflitos.forEach(c => c.resolvido = "ok"); return {ok: true, dados: copia(n.conflitos)} }
        comecarDisputa()
        tryVerify(() => acesoEm("disputa um"), 4000)
        naTela(i => i.text === "Ver lista").clicked()
        naTela(i => i.text === "Manter cadastros e resumos (2)").clicked()
        tryVerify(() => pilha().currentItem !== t, 4000, "“Deixar todas como estão” não encerrou a guia")
    }
    function test_d5_juntar_tambem_volta() {
        n.conflitos = [conflito(1, "Peça", {mesmaPeca: [{id: "a", nome: "Peça A"}, {id: "b", nome: "Peça B"}]}), conflito(2, emDisputa, {texto: "disputa um"})]
        Api.respostas.produto_juntar_previa = d => ({ok: true, dados: {paraId:d.paraId, versao:"v1", divergencias: {fiscal: false, itens: []}}})
        // Como no núcleo: juntadas, as duas ligações levam à mesma peça e a disputa do código acaba.
        Api.respostas.produto_juntar = () => { resolver(1); return resolver(2) }
        comecarDisputa()
        tryVerify(() => acesoEm("disputa um"), 4000)
        naTela(i => i.text === "Ver lista").clicked()
        naTela(i => i.text === "São a mesma peça: juntar").clicked()
        tryVerify(() => botaoDaPergunta("Juntar") !== null)
        passar(250)
        botaoDaPergunta("Juntar").clicked()
        tryVerify(() => pilha().currentItem !== t, 4000, "juntar não encerrou a guia")
    }
    // A volta deve preservar o trabalho da tela de origem.
    function test_d5_volta_nao_perde_o_digitado() {
        abrir()
        ir("vendas")
        editar("Vale por", "15")
        const origem = t
        n.conflitos = [conflito(1, emDisputa, {texto: "disputa um"})]
        comecarDisputa()
        tryVerify(() => acesoEm("disputa um"), 4000)
        naTela(i => i.text === "Deixar como está").clicked()
        tryVerify(() => pilha().currentItem === origem && !pilha().busy, 4000)
        t = origem
        compare(t.secao, "vendas")
        compare(campo("Vale por").texto, "15")
        verify(t.alterado)
        f2()
        compare(n.config.orcamentoValidade, "15")
    }
    // Casos 6 e 7: retirar o caixa (ou aceitar o registro) resolve o que a guia pediu, e a volta tira esta tela.
    readonly property var casosDaVolta: ({
        "retirar o caixa": {id: "caixas.rascunho", falta: () => n.caixas.length > 0, preparar: () => {
            n.caixas = [{nome: "Caixa 9", dispositivo: "d9", eu: false, bloqueia: true, semSinal: false, versao: "0.9.18", retirado: false, podeRetirar: true, identidades: []}]
        }, fazer: () => t.retirarCaixa(n.caixas[0]), comando: "caixa_retirar", feito: () => { n.caixas = [] }},
        "aceitar o registro": {id: "caixas.referencia|venda|v1", falta: () => n.sync.referencias.some(r => r.podeAceitar), preparar: () => {
            n.sync.referencias = [{tabela: "venda", chave: "v1", oQue: "Venda 118", oQueFalta: "Cliente", estado: "faltando", atrasada: true, podeAceitar: true, desde: "20/12", acao: "Restaure a cópia.", aceitaEm: "", aceitaPor: "", aceiteMotivo: ""}]
        }, fazer: () => naTela(i => i.text === "Aceitar como está").clicked(), comando: "referencia_aceitar", feito: () => { n.sync.referencias = [] }}
    })
    function test_volta_da_guia_nao_perde_o_digitado_data() {
        const l = []
        for (const q in casosDaVolta)
            for (const p of ["backup", "vendas", ""])
                l.push({tag: q + (p ? " com " + p + " por salvar" : " sem nada por salvar"), quem: q, parte: p})
        return l
    }
    function test_volta_da_guia_nao_perde_o_digitado(d) {
        const caso = casosDaVolta[d.quem]
        caso.preparar()
        Api.respostas.requisito_conferir = x => ({ok: true, dados: {id: x.id, falta: "Ainda falta resolver.", satisfeito: !caso.falta()}})
        Api.respostas[caso.comando] = () => { caso.feito(); return {ok: true, dados: copia(n.sync)} }
        w.abrir("TelaOrdens")
        tryVerify(() => String(pilha().currentItem).indexOf("TelaOrdens") >= 0)
        passar(350)
        w.guiar("requisito:" + caso.id, "", () => {})
        tryVerify(() => String(pilha().currentItem).indexOf("TelaConfiguracoes") >= 0, 3000, "a guia não abriu")
        t = pilha().currentItem
        passar(400)
        if (d.parte === "backup") { ir("backup"); editar("Horário do backup", "19:45") }
        if (d.parte === "vendas") { ir("vendas"); editar("Vale por", "15") }
        ir("caixas")
        caso.fazer()
        tryVerify(() => w.janelinhasAbertas.length > 0)
        passar(250)
        // O motivo e, para o caixa, a senha do gerente.
        const motivo = naJanelinha(i => i.entrada !== undefined && i.rotulo.indexOf("Motivo") === 0)
        motivo.texto = "saiu da loja"
        motivo.editado()
        naJanelinha(i => i.tipo !== undefined && ["Retirar da loja", "Aceitar"].includes(i.text)).clicked()
        passar(300)
        const senha = naJanelinha(i => i.entrada !== undefined && i.senha === true)
        if (senha) {
            senha.texto = "1234"
            senha.confirmado()
        }
        verify(!caso.falta() || Api.chamados.some(c => c.cmd === caso.comando), "a ação não foi feita")
        if (d.parte !== "") {
            tryVerify(() => t.secao === d.parte, 3000, "VOLTOU_E_PERDEU: " + pilha().currentItem)
            passar(300)
            compare(pilha().currentItem, t, "VOLTOU_E_PERDEU")
            disse("Falta salvar: " + (d.parte === "backup" ? "Backup" : "Vendas") + ". Confira e toque em Salvar (F2).")
            compare(d.parte === "backup" ? campo("Horário do backup").texto : campo("Vale por").texto, d.parte === "backup" ? "19:45" : "15")
            f2()
            compare(d.parte === "backup" ? n.backup.hora : n.config.orcamentoValidade, d.parte === "backup" ? "19:45" : "15")
        }
        tryVerify(() => String(pilha().currentItem).indexOf("TelaOrdens") >= 0, 4000, "NAO_VOLTOU")
    }
    // O que a guia pediu ainda falta, e a pessoa salva outra parte: a tela não pula de volta para o campo da guia.
    function test_guia_por_resolver_nao_tira_da_parte_salva_data() { return Object.keys(casosDaVolta).map(q => ({tag: q})) }
    function test_guia_por_resolver_nao_tira_da_parte_salva(d) {
        const caso = casosDaVolta[d.tag]
        caso.preparar()
        Api.respostas.requisito_conferir = x => ({ok: true, dados: {id: x.id, falta: "Ainda falta resolver.", satisfeito: false}})
        w.guiar("requisito:" + caso.id, "", () => {})
        tryVerify(() => String(pilha().currentItem).indexOf("TelaConfiguracoes") >= 0, 3000, "a guia não abriu")
        t = pilha().currentItem
        passar(400)
        ir("backup")
        editar("Horário do backup", "19:45")
        f2()
        compare(n.backup.hora, "19:45")
        passar(600)
        compare(t.secao, "backup", "PULOU para o campo da guia")
        verify(t.guia, "a guia acabou sem resolver")
        compare(pilha().currentItem, t)
    }
    // O número digitado numa pílula daqui não escreve em campo nenhum (o nome da loja, a tabela de preço, a multa), e o F2
    // não grava nada diferente.
    function test_numero_na_pilula_nao_muda_nada_data() {
        return ["loja", "vendas", "receber", "impressao", "gerente", "caixas", "backup", "aparencia", "corretor"].map(s => ({tag: s}))
    }
    function test_numero_na_pilula_nao_muda_nada(d) {
        n.config.crediarioMulta = "2,00"
        abrir(d.tag)
        const juntar = (item, achar, l) => { if (achar(item)) l.push(item); for (const f of item.children) juntar(f, achar, l); return l }
        const campos = () => juntar(t, i => i.entrada !== undefined && i.rotulo !== undefined, []).map(c => (c.rotulo || c.dica) + "=" + c.texto).join("; ")
        const antes = campos(), config = JSON.stringify(n.config)
        if (d.tag === "receber")
            compare(campo("Multa (uma vez)").texto, "2,00")
        const pilulas = juntar(t, i => i.ativa === true && i.modelData !== undefined && i.visible, [])
        verify(pilulas.length >= (["caixas", "backup"].includes(d.tag) ? 2 : 1))
        for (const p of pilulas) {
            p.forceActiveFocus(Qt.TabFocusReason)
            verify(p.activeFocus)
            keyClick("2")
            keyClick("5")
            compare(campos(), antes, "NUMERO_NO_LUGAR_ERRADO: " + p.modelData.nome)
            verify(p.activeFocus, "CURSOR saiu da pílula " + p.modelData.nome)
        }
        verify(!t.alterado, "ALTERADO sem mudança")
        f2()
        if (["loja", "vendas", "receber"].includes(d.tag)) {
            const pedido = Api.chamados.find(c => c.cmd === "config_salvar").dados
            const lido = JSON.parse(config)
            compare([pedido.cnpjLido, pedido.ufLido], [lido.cnpj, lido.uf])
        }
        compare(JSON.stringify(n.config), config, "GRAVOU o que a pessoa não pediu")
    }
    function test_guia_da_loja_espera_o_resto() {
        w.guiar("requisito:loja.cnpj", "")
        tryVerify(() => String(pilha().currentItem).indexOf("TelaConfiguracoes") >= 0)
        t = pilha().currentItem
        passar(400)
        ir("backup")
        editar("Horário do backup", "19:45")
        ir("loja")
        editar("CNPJ da loja", "11.222.333/0001-81")
        f2()
        compare(gravados(), "config_salvar")
        passar(300)
        compare(pilha().currentItem, t, "voltou e perdeu o ajuste do Backup")
        disse("Falta salvar: Backup.")
        ir("backup")
        f2()
        compare(n.backup.hora, "19:45")
        tryVerify(() => pilha().currentItem !== t, 4000, "salvo o que faltava, não voltou")
    }

    function test_bt7_caixas_mostra_so_a_via_confirmada() {
        const par = {nome:"Caixa BT7", via:"Bluetooth", sincronizadoEm:"", erro:""}
        n.sync = Object.assign({}, n.sync, {ligado:true, pares:[par]})
        abrir("caixas")
        const linha = () => naTela(i => typeof i.text === "string" && i.text.startsWith("Caixa BT7 · "))
        tryVerify(() => !!linha())
        verify(!linha().text.includes("via Bluetooth"), "Não houve troca")
        editar("Endereço dos outros caixas", "caixa-em-edicao")
        function atualizar(valores) {
            n.sync = Object.assign({}, n.sync, {pares:[Object.assign({}, par, valores)]})
            t.recarregarReferencias()
            tryVerify(() => !!linha())
        }
        par.sincronizadoEm = new Date().toISOString()
        atualizar({})
        tryVerify(() => linha().text.includes("via Bluetooth"))
        atualizar({via:""})
        verify(!linha().text.includes("via Bluetooth"))
        atualizar({via:"Wi-Fi"})
        verify(linha().text.includes("via Wi-Fi"))
        atualizar({erro:"Confira a data"})
        verify(linha().text.includes("Confira a data") && !linha().text.includes("via Bluetooth"))
        compare(t.dadosSync().enderecos, "caixa-em-edicao")
    }
    function simularConsultaFiscal() {
        Api.respostas.fiscal_conferir = () => ({ok: true, dados: {uf: "", ufs: ["RJ", "SP"], data: "2026-12-23", conferencia: null, totalPecas: 0,
            regras: [], alteradas: [], conflitos: [], substituto: [], aDefinir: [], semNcm: [], semCest: [], monofasicas: [], monofasicoVale: false, regrasPuladas: []}})
    }
    QtObject {
        id: fiscalDeTeste
        property var eventos: []
        function confirmar(titulo, mensagem, botao, acao, tipo) {
            eventos.push([titulo, botao, tipo || ""])
            if (tipo === "perigo")
                acao()
        }
        function chamarGerente(comando, dados, depois) {
            eventos.push([comando, dados])
            depois({ok:false, erro:"Conferência de teste"})
        }
        function avisar(texto, tipo) { eventos.push([texto, tipo]) }
    }
    function test_c8_fiscal_sem_janela_data() {
        return ["TelaFiscal", "EmissaoFiscal", "SecaoNotasFiscais"].map(nome => ({tag:nome}))
    }
    function test_c8_fiscal_sem_janela(d) {
        simularConsultaFiscal()
        const c = Qt.createComponent("rustinho/" + d.tag + ".qml")
        compare(c.status, Component.Ready, c.errorString())
        const fora = c.createObject(null)
        verify(!!fora)
        ServicosDaTela.desregistrar(w)
        try {
            fiscalDeTeste.eventos = []
            function acionar() {
                if (d.tag === "TelaFiscal")
                    fora.desligarFiscal()
                else if (d.tag === "EmissaoFiscal")
                    fora.usar("serie", "2", "Série", 2, 7)
                else {
                    fora.detalhe = {nota:{id:"teste", numero:0}, explicacao:"Teste", pedeConsulta:false, podeDescartar:true}
                    fora.descartar()
                }
            }
            verify(!ServicosDaTela.disponivel)
            acionar()
            compare(fiscalDeTeste.eventos, [])
            verify(ServicosDaTela.registrar(fiscalDeTeste))
            acionar()
            const erro = ["Conferência de teste","erro"]
            if (d.tag === "TelaFiscal")
                compare(fiscalDeTeste.eventos, [["Desligar o fiscal neste computador?", "Desligar", ""]])
            else if (d.tag === "EmissaoFiscal")
                compare(fiscalDeTeste.eventos, [["fiscal_descoberta_usar", {campo:"serie", valor:"2", ambiente:2, ultimoNumero:7}], erro])
            else
                compare(fiscalDeTeste.eventos, [["Descartar esta nota?", "Descartar","perigo"], ["nota_descartar",{id:"teste"}], erro])
        } finally {
            ServicosDaTela.desregistrar(fiscalDeTeste)
            ServicosDaTela.registrar(w)
            fora.destroy()
            wait(10)
        }
    }
    // TEL-30. Na loja, Fiscal é parte de Configurações. O modo avulso serve só às provas de tela.
    function test_tel30_fiscal_somente_em_configuracoes() {
        simularConsultaFiscal()
        abrir()
        const profundidade = pilha().depth
        ir("fiscal")
        tryVerify(() => !!naTela(i => i.nomeNaNavegacao === "Fiscal" && i.embutida === true))
        compare(pilha().currentItem, t)
        compare(pilha().depth, profundidade)
    }
    // A guia veio do Fiscal, nesta mesma tela: a volta não tira nada da vista, então não espera o Backup.
    function guiaDoFiscal() {
        simularConsultaFiscal()
        abrir("backup")
        editar("Horário do backup", "19:99")
        n.recusas.backup_salvar = {campo: "hora", erro: "Escreva o horário assim: 18:00."}
        f2()
        compare(campo("Horário do backup").erro, "Escreva o horário assim: 18:00.")
        n.recusas = ({})
        t.secao = "fiscal"
        wait(100)
        w.guiar("requisito:loja.uf_cnpj", "")
        tryVerify(() => t.guia !== null && t.secao === "loja")
        passar(400)
        compare(pilha().currentItem, t)
    }
    function test_guia_do_fiscal_volta_com_o_backup_por_salvar() {
        guiaDoFiscal()
        // Nada mudou na Loja: o F2 fica nela, no que a guia pede, e não vai para o Backup.
        n.recusas.config_salvar = {campo: "cnpj", erro: "Preencha o CNPJ da loja."}
        f2()
        compare(t.secao, "loja")
        compare(campo("CNPJ da loja").erro, "Preencha o CNPJ da loja.")
        disse("Falta salvar: Backup.")
        n.recusas = ({})
        editar("CNPJ da loja", "11.222.333/0001-81")
        f2()
        tryVerify(() => t.guia === null, 4000, "salvo o que a guia pedia, não voltou ao Fiscal")
        compare(t.secao, "fiscal")
        compare(pilha().currentItem, t)
        verify(t.alterado)
        ir("backup")
        compare(campo("Horário do backup").texto, "19:99", "a volta apagou o ajuste do Backup")
    }
    function test_guia_do_fiscal_descartar() {
        guiaDoFiscal()
        ir("fiscal")
        w.retornar(true)
        tryVerify(() => pergunta() !== null, 2000, "a saída não perguntou")
        passar(250)
        botaoDaPergunta("Descartar").clicked()
        tryVerify(() => t.guia === null, 4000)
        compare(pilha().currentItem, t)
        compare(t.secao, "fiscal")
        verify(!t.alterado, "descartou, e ainda diz Não salvo")
        ir("backup")
        compare(campo("Horário do backup").texto, "18:00")
        compare(campo("Horário do backup").erro, "", "o erro do que foi descartado ficou aceso")
    }

    // ---------------------------------------------------------------- D8, D10 e o subtítulo
    function test_d8_caminho_que_existe() {
        n.caixas = [{dispositivo: "d2", nome: "Caixa 2", texto: "Em dia.", situacao: "compativel", identidades: [{codigo: "AB", chave: "1"}, {codigo: "CD", chave: "2"}]}]
        abrir("caixas")
        const caminho = "Configurações › Simultaneidade › Caixas"
        naTela(i => i.text === "Versão dos caixas" && i.clicked).clicked()
        const aviso = naTela(i => String(i.text).indexOf("Este caixa tem duas identidades") === 0)
        verify(aviso.text.indexOf("(" + caminho + ")") > 0, aviso.text)
        naTela(i => i.text === "Retirar a identidade AB").clicked()
        tryVerify(() => procurar(w.Overlay.overlay, i => i.visible && String(i.text).indexOf("em " + caminho + ")") > 0) !== null, 2000,
                  "a pergunta manda a um lugar que não existe")
        keyClick(Qt.Key_Escape)
        tryVerify(() => !ServicosDaTela.temJanelinhaAberta)
        t.aoEsc()
        naTela(i => i.text === "Pendências da troca de dados" && i.clicked).clicked()
        verify(naTela(i => i.text === "alterações guardadas, ainda sem aplicar" || i.subtitulo === "alterações guardadas, ainda sem aplicar"))
    }
    function referencias(quantas, estado, de) {
        const l = []
        for (let i = 0; i < quantas; ++i)
            l.push({tabela: "venda", chave: (de || "r") + i, oQue: "Venda " + (de || "r") + i, desde: "12/12/2026", oQueFalta: "Cliente", estado: estado,
                    atrasada: false, acao: "", podeAceitar: false, aceitaPor: "Ana", aceitaEm: "", aceiteMotivo: ""})
        return l
    }
    function test_d10_diz_quantos_faltam_data() {
        return [
            {tag: "vinte", l: referencias(20, "inconsistente"), quantos: 20},
            {tag: "vinte e um", l: referencias(21, "inconsistente"), quantos: 21},
            {tag: "vinte e sete", l: referencias(27, "inconsistente"), quantos: 27},
            // Os que só esperam outro caixa não aparecem na lista e não entram na conta.
            {tag: "esperando", l: referencias(20, "inconsistente").concat(referencias(9, "esperando", "e")), quantos: 20},
            // O núcleo manda até 100: daí em diante, o número é o mínimo.
            {tag: "cem", l: referencias(100, "inconsistente"), quantos: 100},
            // Cortada em 100, só com aceitos à vista: não dá para dizer que os de fora também foram aceitos.
            {tag: "cem aceitos", l: referencias(100, "aceito", "a"), quantos: 100, primeiro: "Venda a0"},
            {tag: "cem, três por resolver", l: referencias(97, "aceito", "a").concat(referencias(3, "inconsistente")),
             quantos: 100, primeiro: "Venda r0"},
            // Os já aceitos não tapam os que faltam resolver.
            {tag: "aceitos antes", l: referencias(25, "aceito", "a").concat(referencias(3, "inconsistente")), quantos: 28, primeiro: "Venda r0"},
            {tag: "mais um aceito", l: referencias(21, "aceito", "a"), quantos: 21, primeiro: "Venda a0"}
        ]
    }
    // O roteiro dos avisos (telas_avisos_topo.py) clica na parte de baixo do botão do backup, com a página rolada: o botão e
    // o começo do conteúdo têm nome, e o texto fica no meio do botão.
    function test_lugares_do_roteiro_dos_avisos() {
        abrir("backup")
        const b = naTela(i => i.objectName === "fazerBackupAgora"), r = naTela(i => i.objectName === "rolagemDasConfiguracoes")
        verify(b && r, "sem o nome do botão ou o do conteúdo")
        const l = b.mapToItem(null, 0, 0), c = r.mapToItem(null, 0, 0)
        const texto = procurar(b, i => i !== b && i.visible === true && i.text === "Fazer backup agora" && i.contentWidth !== undefined)
        const meio = texto.mapToItem(null, 0, texto.height / 2).y, abaixo = Math.floor(b.height / 3)
        verify(Math.abs(meio - l.y - b.height / 2) <= 1.5, "o texto fora do meio do botão")
        verify(meio + abaixo < l.y + b.height - 4, "o clique sai do botão")
        const abas = naTela(i => i.nome === "Partes de Simultaneidade" && i.modelo !== undefined)
        verify(abas && c.y >= abas.mapToItem(null, 0, abas.height).y && c.y <= l.y, "o conteúdo começa por baixo das abas")
    }
    function test_d10_diz_quantos_faltam(d) {
        n.sync.referencias = d.l
        abrir("caixas")
        // Dev4. Todos os registros recebidos ficam à vista, inclusive depois do vigésimo.
        const mais = naTela(i => i.objectName === "maisReferencias")
        const minimo = d.l.length >= 100 ? "Pelo menos " : ""
        const faltam = d.l.filter(r => r.estado === "inconsistente").length
        compare(mais.text, minimo + d.quantos + " registros · " + faltam + " por resolver nesta lista.")
        let vistos = 0
        naTela(i => { if (String(i.text).startsWith("<b>Venda ")) ++vistos; return false })
        compare(vistos,d.quantos)
        const linha = naTela(i => String(i.text).indexOf("<b>Venda ") === 0)
        verify(linha.text.indexOf("<b>" + (d.primeiro || "Venda r0") + "</b>") === 0, linha.text)
    }
}
"""

TIPOS = {"ok", "erro", "info", "acao"}


def textos(raiz):
    """D7 e D8 no texto das telas desta tarefa: o tipo do recado existe e o caminho também."""
    erros = []
    for tela in ("TelaConfiguracoes", "SecaoBackup", "TelaPendenciasXml", "TelaDuplicatas"):
        qml = (raiz / "app/qml" / (tela + ".qml")).read_text(encoding="utf-8")
        for m in re.finditer(r'\bavisar\((.*)', qml):
            erros += [f"{tela}: o recado usa o tipo \"{t}\", que não existe" for t in re.findall(r',\s*"(\w+)"\)\s*$', m[1]) if t not in TIPOS]
        if "Configurações › Caixas da loja" in qml:
            erros.append(f"{tela}: manda a \"Configurações › Caixas da loja\", que não existe")
    # O núcleo identifica a disputa. A guia continua válida ao mudar o título.
    nucleo = (raiz / "nucleo/src/troca/sync/conflitos.rs").read_text(encoding="utf-8")
    tela = (raiz / "app/qml/TelaDuplicatas.qml").read_text(encoding="utf-8")
    if "disputa_fornecedor = true" not in nucleo or ".disputaFornecedor" not in tela:
        erros.append("Duplicatas não identifica a disputa do fornecedor")
    return erros


if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    erros = [] if sys.argv[2:] else textos(raiz)
    for e in erros:
        print("REPROVADO:", e)
    codigo = bancada.rodar(raiz, CENA, api=API, extras={"Sistema": SISTEMA}, casos=["Configuracoes024::" + c for c in sys.argv[2:]], tempo=400)
    if not sys.argv[2:]:
        # O computador lento, em que cada quadro demora: o campo recusado aparece mesmo assim.
        os.environ["QT_QPA_UPDATE_IDLE_TIME"] = "500"
        codigo = max(codigo, bancada.rodar(raiz, CENA, api=API, extras={"Sistema": SISTEMA}, tempo=400,
                                           casos=["Configuracoes024::" + c for c in ("test_d4_recusada_para_nela:backup", "test_d4_recusada_para_nela:caixas")]))
    raise SystemExit(codigo or bool(erros))
