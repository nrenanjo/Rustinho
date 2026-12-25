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
- D5: a guia "Itens de XML esperando o gerente" acende os botões da disputa, passa à próxima e volta na última; retirado o
  caixa ou aceito o registro que a guia pediu, a volta também espera o que está por salvar; salvar outra parte com a guia
  por resolver não tira a pessoa de lá;
- o número digitado numa pílula não escreve em campo nenhum, e o F2 não grava nada diferente;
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
    function comResumo(cmd, d) { return d }
    function gerentesParaEscolher() { return [] }
    function comGerenteEscolhido(d) { return d }
    // Como no programa: a resposta chega depois, com a janelinha que pediu já fechada.
    function chamarDemorado(cmd, dados, texto, depois) { const r = responder(cmd, dados); Qt.callLater(() => depois(r)) }
    function chamarAperto(painel, cmd, dados, depois) { chamarDemorado(cmd, dados, "", depois) }
""")
# O Main relê o estado do programa depois de cada gravação da loja.
SISTEMA = bancada.SISTEMA.replace("    function fazendo()", "    function movimento_reduzido_sistema() { return false }\n    function fazendo()")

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
    function novoNucleo() {
        return {
            gerente: true, recusas: ({}),
            config: {loja: "Loja", caixa: "Caixa 1", cnpj: "", uf: "", ufs: ["RJ", "SP"], endereco: "", telefone: "", imprimirDireto: false,
                     imprimirLocal: false, crediarioMulta: "", crediarioJuros: "", crediarioCarencia: "", orcamentoValidade: "30",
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
    function conflito(id, oQue, resto) {
        return Object.assign({id: id, tipo: "", oQue: oQue, texto: "Dois caixas mexeram.", quando: "12/12/2026", caixa: "Caixa 2", campos: [],
                              podeUsar: true, resolvido: "", tabela: "x", registroId: "", compensacao: "", juncao: null, mesmaPeca: null}, resto || {})
    }
    function disputasAbertas() { return n.conflitos.filter(c => c.oQue === emDisputa && !c.resolvido).length }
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
            Object.assign(n[onde], d)
            return ok(n[onde])
        }
        return {
            menu: ok({todos: []}), avisos_do_dia: ok([]), trabalho_listar: ok([]), produtos_buscar: ok({itens: [], total: 0, temMais: false}),
            permissao: () => ok({pode: n.gerente}),
            config_ler: () => ok(n.config), config_salvar: grava("config_salvar", "config"), computador_salvar: grava("computador_salvar", "config"),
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
    readonly property var gravacoes: ["config_salvar", "computador_salvar", "gerente_salvar", "sync_salvar", "backup_salvar"]
    function gravados() { return Api.chamados.map(c => c.cmd).filter(c => gravacoes.includes(c)).join() }
    function avisos() {
        const a = procurar(w.contentItem, i => i.fila !== undefined && i.telaDoErro !== undefined)
        return (a.ativo ? [a.texto] : []).concat(a.fila.map(f => f.texto)).join(" | ")
    }
    function avisoItem() { return procurar(w.contentItem, i => i.fila !== undefined && i.telaDoErro !== undefined) }
    function avisoAVista() { const a = avisoItem(); return a.ativo ? a.texto : "" }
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
        return [{tag: "sobre", vai: "vendas"}, {tag: "aparencia", vai: "vendas"}, {tag: "duplicatas", vai: "vendas"},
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
        verify(botao())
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
        const salvar = () => naTela(i => i.text === d.botao && i.atalho !== "F2" && i.tipo !== undefined).clicked()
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
    function test_d2_senha_do_gerente_data() { return [{tag: "liberar"}, {tag: "simultaneidade"}, {tag: "fiscal"}] }
    function test_d2_senha_do_gerente(d) {
        n.gerente = false
        abrir()
        verify(!t.completo)
        editar("Nome deste computador", "Balcão")
        n.gerente = true
        if (d.tag === "liberar")
            t.liberar()
        else
            t.escolherSecao(d.tag)
        verify(t.completo)
        t.secao = "loja"
        compare(campo("Nome deste computador").texto, "Balcão", "a senha do gerente apagou o que a pessoa digitou")
        compare(campo("Nome da loja").texto, "Loja")
        verify(t.alterado)
        f2()
        compare(n.config.caixa, "Balcão")
    }
    // A outra escolha que quem não é gerente pode mudar aqui.
    function test_d2_senha_do_gerente_e_a_impressora() {
        const direto = "Imprimir direto na impressora padrão (sem abrir o PDF antes)"
        n.gerente = false
        abrir()
        ir("impressao")
        marcar(direto)
        n.gerente = true
        t.liberar()
        verify(t.completo)
        verify(naTela(i => i.text === direto && i.checked === true), "a senha do gerente desfez a escolha")
        verify(t.alterado)
        f2()
        compare(n.config.imprimirDireto, true)
    }
    function test_d2_simultaneidade_com_a_loja_mudada() {
        n.gerente = false
        abrir()
        n.gerente = true
        t.liberar()
        editar("Nome da loja", "Loja Nova")
        n.conflitos = [conflito(1, "Peça", {texto: "chegou agora"})]
        t.escolherSecao("simultaneidade")
        compare(t.secao, "duplicatas")
        verify(naTela(i => i.text === "chegou agora"), "a parte que abriu não foi lida")
        ir("loja")
        compare(campo("Nome da loja").texto, "Loja Nova", "abrir a Simultaneidade apagou a Loja")
    }

    // A troca de dados mudou depois que a loja foi liberada: a Simultaneidade mostra a de agora.
    function test_d2_simultaneidade_rele_a_troca_data() { return [{tag: "sem mexer"}, {tag: "com o endereço por salvar", digitado: "caixa7"}] }
    function test_d2_simultaneidade_rele_a_troca(d) {
        n.gerente = false
        abrir()
        n.gerente = true
        t.liberar()
        compare(t.completo, true)
        if (d.digitado) {
            // A pessoa já esteve em Caixas e deixou o endereço por salvar.
            t.secao = "caixas"
            editar("Endereço dos outros caixas", d.digitado)
            t.secao = "loja"
        }
        n.sync = Object.assign(copia(n.sync), {ligado: true, enderecos: "caixa2", pendencias: 4})
        t.escolherSecao("simultaneidade")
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
        editar("Senha de um gerente (backup de antes da 0.9.11: a senha do backup)", "segredo1")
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
        n.gerente = false
        abrir()
        editar("Nome deste computador", "Balcão")
        t.verBackup = true
        ir("backup"); editar("Horário do backup", "19:45")
        n.recusas.computador_salvar = {erro: "Tente salvar de novo."}
        sairESalvar()
        compare(gravados(), "computador_salvar")
        compare(t.secao, "loja")
        disse("Tente salvar de novo.")
        disse("Falta salvar: Este computador e Backup.")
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
            avisoItem().sair("toque")
        }
    }
    // O erro que não é de um campo, sem nada mais por salvar, continua sozinho.
    function test_d4_erro_sem_campo() {
        abrir(); ir("backup"); editar("Horário do backup", "19:45")
        n.recusas.backup_salvar = {erro: "O disco está cheio."}
        f2()
        compare(avisos(), "O disco está cheio.")
        ir("vendas"); editar("Vale por", "15"); ir("backup")
        avisoItem().sair("toque")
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
        tryVerify(() => String(pilha().currentItem).indexOf("TelaConfiguracoes") >= 0)
        t = pilha().currentItem
        compare(t.secao, "duplicatas")
    }
    function test_d5_disputa_acende_e_volta() {
        // Dez diferenças comuns antes: a disputa nasce fora da vista.
        for (let i = 1; i <= 10; ++i)
            n.conflitos.push(conflito(i, "Peça"))
        n.conflitos.push(conflito(50, emDisputa, {texto: "resolvida antes", resolvido: "ok"}),
                         conflito(51, emDisputa, {texto: "disputa um"}), conflito(52, emDisputa, {texto: "disputa dois"}))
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
    function test_d5_fica_em_tambem_volta() {
        n.conflitos = [conflito(1, "Junção em disputa", {juncao: {produtoId: "d", opcoes: [{id: "a", nome: "Peça A"}, {id: "b", nome: "Peça B"}]}}),
                       conflito(2, emDisputa, {texto: "disputa um"})]
        // Como no núcleo: escolhida a junção, as duas ligações levam à mesma peça e a disputa do código acaba.
        Api.respostas.produto_juncao_escolher = () => { resolver(1); return resolver(2) }
        comecarDisputa()
        tryVerify(() => acesoEm("disputa um"), 4000)
        naTela(i => i.text === "Fica em Peça B").clicked()
        tryVerify(() => pilha().currentItem !== t, 4000, "\\"Fica em…\\" não encerrou a guia")
    }
    // Fechadas as disputas por outro caminho, a guia também volta.
    function test_d5_deixar_todas_tambem_volta() {
        n.conflitos = [conflito(1, "Peça"), conflito(2, "Peça"), conflito(3, emDisputa, {texto: "disputa um"})]
        Api.respostas.conflitos_manter_todos = () => { n.conflitos.forEach(c => c.resolvido = "ok"); return {ok: true, dados: copia(n.conflitos)} }
        comecarDisputa()
        tryVerify(() => acesoEm("disputa um"), 4000)
        naTela(i => i.text === "Deixar todas como estão").clicked()
        tryVerify(() => pilha().currentItem !== t, 4000, "“Deixar todas como estão” não encerrou a guia")
    }
    function test_d5_juntar_tambem_volta() {
        n.conflitos = [conflito(1, "Peça", {mesmaPeca: [{id: "a", nome: "Peça A"}, {id: "b", nome: "Peça B"}]}), conflito(2, emDisputa, {texto: "disputa um"})]
        Api.respostas.produto_juntar_previa = () => ({ok: true, dados: {divergencias: {fiscal: false, itens: []}}})
        // Como no núcleo: juntadas, as duas ligações levam à mesma peça e a disputa do código acaba.
        Api.respostas.produto_juntar = () => { resolver(1); return resolver(2) }
        comecarDisputa()
        tryVerify(() => acesoEm("disputa um"), 4000)
        naTela(i => i.text === "São a mesma peça: juntar").clicked()
        tryVerify(() => botaoDaPergunta("Juntar") !== null)
        passar(250)
        botaoDaPergunta("Juntar").clicked()
        tryVerify(() => pilha().currentItem !== t, 4000, "juntar não encerrou a guia")
    }
    // A volta da guia tira a tela da pilha: o que falta salvar vem antes.
    function test_d5_volta_nao_perde_o_digitado() {
        n.conflitos = [conflito(1, emDisputa, {texto: "disputa um"})]
        comecarDisputa()
        tryVerify(() => acesoEm("disputa um"), 4000)
        ir("vendas")
        editar("Vale por", "15")
        ir("duplicatas")
        naTela(i => i.text === "Deixar como está").clicked()
        passar(300)
        compare(pilha().currentItem, t, "voltou e perdeu o que a pessoa digitou")
        compare(t.secao, "vendas")
        disse("Falta salvar: Vendas.")
        tryVerify(() => acesos().length === 0, 2000, "a luz ficou acesa no lugar da disputa que saiu")
        f2()
        compare(n.config.orcamentoValidade, "15")
        tryVerify(() => pilha().currentItem !== t, 4000, "salvo o que faltava, não voltou")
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

    // A guia veio do Fiscal, nesta mesma tela: a volta não tira nada da vista, então não espera o Backup.
    function guiaDoFiscal() {
        Api.respostas.fiscal_conferir = () => ({ok: true, dados: {uf: "", ufs: ["RJ", "SP"], data: "2026-12-23", conferencia: null, totalPecas: 0,
            regras: [], alteradas: [], conflitos: [], substituto: [], aDefinir: [], semNcm: [], semCest: [], monofasicas: [], monofasicoVale: false, regrasPuladas: []}})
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
        const aviso = naTela(i => String(i.text).indexOf("Este caixa tem duas identidades") === 0)
        verify(aviso.text.indexOf("(" + caminho + ")") > 0, aviso.text)
        naTela(i => i.text === "Retirar a identidade AB").clicked()
        tryVerify(() => procurar(w.Overlay.overlay, i => i.visible && String(i.text).indexOf("em " + caminho + ")") > 0) !== null, 2000,
                  "a pergunta manda a um lugar que não existe")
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
            {tag: "vinte", l: referencias(20, "inconsistente"), diz: ""},
            {tag: "vinte e um", l: referencias(21, "inconsistente"), diz: "E mais 1. Resolva estes e o outro aparece."},
            {tag: "vinte e sete", l: referencias(27, "inconsistente"), diz: "E mais 7. Resolva estes e os outros aparecem."},
            // Os que só esperam outro caixa não aparecem na lista e não entram na conta.
            {tag: "esperando", l: referencias(20, "inconsistente").concat(referencias(9, "esperando", "e")), diz: ""},
            // O núcleo manda até 100: daí em diante, o número é o mínimo.
            {tag: "cem", l: referencias(100, "inconsistente"), diz: "E pelo menos mais 80. Resolva estes e os outros aparecem."},
            // Cortada em 100, só com aceitos à vista: não dá para dizer que os de fora também foram aceitos.
            {tag: "cem aceitos", l: referencias(100, "aceito", "a"), diz: "E pelo menos mais 80.", primeiro: "Venda a0"},
            {tag: "cem, três por resolver", l: referencias(97, "aceito", "a").concat(referencias(3, "inconsistente")),
             diz: "E pelo menos mais 80. Resolva estes e os outros aparecem.", primeiro: "Venda r0"},
            // Os já aceitos não tapam os que faltam resolver.
            {tag: "aceitos antes", l: referencias(25, "aceito", "a").concat(referencias(3, "inconsistente")), diz: "E mais 8, já aceitos pelo gerente.", primeiro: "Venda r0"},
            {tag: "mais um aceito", l: referencias(21, "aceito", "a"), diz: "E mais 1, já aceito pelo gerente.", primeiro: "Venda a0"}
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
        const mais = naTela(i => /^E (pelo menos )?mais \\d/.test(String(i.text)))
        compare(mais ? mais.text : "", d.diz)
        const linha = naTela(i => String(i.text).indexOf("<b>Venda ") === 0)
        verify(linha.text.indexOf("<b>" + (d.primeiro || "Venda r0") + "</b>") === 0, linha.text)
    }
}
"""

TIPOS = {"ok", "erro", "info", "aviso"}


def textos(raiz):
    """D7 e D8 no texto das telas desta tarefa: o tipo do recado existe e o caminho também."""
    erros = []
    for tela in ("TelaConfiguracoes", "SecaoBackup", "TelaPendenciasXml"):
        qml = (raiz / "app/qml" / (tela + ".qml")).read_text(encoding="utf-8")
        for m in re.finditer(r'\bavisar\((.*)', qml):
            erros += [f"{tela}: o recado usa o tipo \"{t}\", que não existe" for t in re.findall(r',\s*"(\w+)"\)\s*$', m[1]) if t not in TIPOS]
        if "Configurações › Caixas da loja" in qml:
            erros.append(f"{tela}: manda a \"Configurações › Caixas da loja\", que não existe")
    # O nome da disputa é o que o núcleo escreve.
    nome = "Código do fornecedor em disputa"
    for arq in ("nucleo/src/troca/sync/conflitos.rs", "app/qml/TelaConfiguracoes.qml"):
        if f'"{nome}"' not in (raiz / arq).read_text(encoding="utf-8"):
            erros.append(f"{arq}: não tem mais o nome \"{nome}\"")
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
