#!/usr/bin/env python3
"""Fechar o Rustinho vale na primeira vez, e nenhuma pergunta some calada. Com o programa inteiro (Main.qml) e o núcleo de
mentira.

- fechar com os dados abrindo (loja pronta, primeira vez, abertura com erro, loja antiga sendo guardada): a tela diz
  "Fechando o Rustinho…", nada é interrompido, e o programa fecha sozinho quando a abertura termina, com a cópia de
  segurança de sempre;
- a pergunta de fechar que a tela nova tirou da frente volta a ser um pedido de fechar, sem passar por cima do código de
  recuperação; a que deu lugar a outra pergunta (o fim da operação que pergunta algo) vale quando a outra fechar; gravar
  não responde a pergunta de fechar (com o Api de verdade, em qml_abrir_e_fechar_gravacao.py);
- as outras perguntas sem resposta, da janela ou da tela que sai: a tela diz que nada foi feito, e nada é feito (todas as
  janelinhas, uma a uma, em qml_024_janelinhas_telas.py);
- "Continuar de onde parou?", do Início, volta quando a mesma pessoa entra de novo;
- esconder um aviso leva a marca do acontecimento que a pessoa viu: a notícia nova continua aparecendo.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_abrir_e_fechar.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

API = bancada.API.replace("    function esquecer(canal) {}\n", """    function esquecer(canal) {}
    property string ativo: ""
    signal conferirConsultas()
    signal saidaConfirmada()
    function comandoAtivo() { return ativo }
""")

SISTEMA = """pragma Singleton
import QtQuick
QtObject {
    signal guardou(string erro, string pasta)
    signal aberto(string erro)
    signal salvou(int pedido, string resposta)
    property bool rodando: false
    property bool antiga: false
    property int aberturas: 0
    function ocupado() { return rodando }
    function abrir_em_segundo_plano() { aberturas += 1; rodando = true }
    function comecar_loja_nova() { rodando = true; return true }
    // Como a ponte: solta a trava e avisa, na mesma hora.
    function terminar(erro) { rodando = false; aberto(erro) }
    function terminarGuarda(erro) { rodando = false; guardou(erro, "lojas-guardadas/x") }
    function loja_de_antes_da_beta() { return antiga }
    function atualizacao_falhou() { return false }
    function dados_de_versao_mais_nova() { return false }
    function movimento_reduzido_sistema() { return true }
    function excluir_da_captura(ligar) { return true }
    function anotar_desenho(api) {}
    property string andamento: ""
    function fazendo() { return andamento }
}
"""

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "AbrirEFechar"
    when: windowShown
    width: 200; height: 100
    property var w: null
    property var estado: null
    property string codigo: ""
    property var avisos: []
    property var escondidos: []
    property int feitos: 0

    Component { id: telaComMotivo; Item { PerguntaMotivo { objectName: "motivoDaTela" } } }

    function init() {
        estado = {primeiraVez: false, usuario: null, tema: "dely", loja: "Loja", caixa: "Caixa 1"}
        codigo = ""
        avisos = []
        escondidos = []
        feitos = 0
        Api.ativo = ""
        Api.chamados = []
        Sistema.antiga = false
        Sistema.rodando = false
        Sistema.aberturas = 0
        Sistema.andamento = ""
        Api.respostas = {
            estado: () => ({ok: true, dados: teste.estado}),
            lembranca_ler: {ok: true, dados: {de: "u1", estado: null}},
            lembranca_guardar: d => ({ok: true, dados: {apagado: d.estado === null}}),
            usuarios_entrada: {ok: true, dados: []}, menu: {ok: true, dados: {todos: [umaFuncao]}},
            avisos_do_dia: () => ({ok: true, dados: {avisos: avisos.filter(a => !escondidos.includes(a.id + "/" + a.marca)), dispensados: []}}),
            // A regra do núcleo: sem a marca, vale a do aviso de agora.
            aviso_dispensar: d => {
                escondidos = escondidos.concat(d.id + "/" + (d.marca === undefined ? avisos.find(a => a.id === d.id).marca : d.marca))
                return {ok: true, dados: {dispensado: true}}
            },
            trabalho_listar: {ok: true, dados: {meus: [], deOutroCaixa: [], deUsuariosDesativados: [], deixadosNaQueda: [],
                                                outrosAtivos: {usuariosComTrabalho: 0, totalTrabalhos: 0}}},
            permissao: {ok: true, dados: {pode: true}}, backup_ao_fechar: {ok: true, dados: null},
            config_ler: {ok:true,dados:{loja:"Loja",caixa:"Caixa 1",cnpj:"",uf:"",ufs:[],endereco:"",telefone:"",
                imprimirDireto:false,imprimirLocal:false,crediarioMulta:"",crediarioJuros:"",crediarioCarencia:"",
                orcamentoValidade:"30",rodapeVenda:"",rodapeOrcamento:"",rodapeOs:"",verLucro:false,
                versao:"0",pecas:0,dados:"",dispositivo:"d1",tabelas:[]}},
            // Entregue uma vez só, como no núcleo.
            codigo_de_recuperacao_ver: () => { const c = codigo; codigo = ""; return {ok: true, dados: c ? {codigo: c} : null} },
            trabalho_fechamento_avaliar: d => ({ok: true, dados: d.comandoAtivo
                ? {emAndamento: true, titulo: "Há uma operação em andamento", explicacao: "Ela ainda não terminou.", textoSair: "Fechar agora"}
                : {emAndamento: false}})
        }
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        verify(w)
        w.showNormal()
        w.width = 1280
        w.height = 760
        wait(60)
    }
    function cleanup() {
        w.visible = false
        w.destroy()
        w = null
        wait(20)
    }

    readonly property var umaFuncao: ({id: "pecas", titulo: "Peças", descricao: "As peças", icone: "pecas", disponivel: true, fixo: false, podeFixar: true})
    function umaNoticia(marca) {
        return {id: "copia_mudou", assunto: "copia_mudou", classe: "noticia", frase: "Notícia " + marca, funcao: "pecas",
                categoria: "informativa", botoes: [], guardado: false, resolver: "", alvo: "", marca: marca}
    }
    function pedidos(cmd) { return Api.chamados.filter(c => c.cmd === cmd).length }
    function achar(item, quer) {
        if (!item || !item.visible || item.opacity === 0)
            return null
        if (quer(item))
            return item
        for (const f of item.children) {
            const r = achar(f, quer)
            if (r)
                return r
        }
        return null
    }
    function naTela(quer) { return achar(w.contentItem, quer) || achar(w.Overlay.overlay, quer) }
    // Na tela, ou num aviso do abismo (ele fica fora das telas, na raiz da janela).
    function le(texto) {
        return naTela(i => typeof i.text === "string" && i.text.indexOf(texto) >= 0)
            || w.avisosDoAbismo.vivas().some(c => w.avisosDoAbismo.dizer(c).texto.indexOf(texto) >= 0)
    }
    // As pílulas do abismo, com a janela como está.
    function pilulas(texto) {
        const l = [], ver = i => {
            if (i.objectName === "pilulaDoAviso" && !i.saindo && i.texto.indexOf(texto) >= 0)
                l.push(i)
            Array.from(i.children).forEach(ver)
        }
        let raiz = w.contentItem
        while (raiz.parent)
            raiz = raiz.parent
        ver(raiz)
        return l
    }
    function clicar(texto) {
        const b = naTela(i => i.text === texto && typeof i.clicked === "function")
        verify(b, "sem o botão " + texto)
        mouseClick(b)
    }
    function pilha() { return achar(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined) }
    function telaAtual(nome) { return String(pilha().currentItem).indexOf(nome) === 0 }
    function fechou() { return !w.visible }
    function comLoja() {
        Sistema.terminar("")
        tryVerify(() => telaAtual("TelaEntrar"), 3000)
        tryVerify(() => !le("Abrindo o Rustinho"), 2000)
        Api.chamados = []
    }

    // ---- fechar enquanto abre ----
    function test_fechar_abrindo_data() {
        return [{tag: "loja", copias: 1}, {tag: "primeira vez", primeira: true, copias: 0},
                {tag: "erro", erro: "Não deu para abrir os dados da loja.", copias: 0}, {tag: "dois pedidos", vezes: 2, copias: 1}]
    }
    function test_fechar_abrindo(d) {
        estado.primeiraVez = d.primeira === true
        compare(Sistema.aberturas, 1)
        tryVerify(() => le("Abrindo o Rustinho…"), 2000)
        for (let i = 0; i < (d.vezes || 1); ++i)
            w.close()
        passar(400)
        verify(!fechou(), "INTERROMPEU: fechou com os dados abrindo")
        verify(le("Fechando o Rustinho…"), "FECHANDO: a tela não diz que está fechando")
        verify(!le("Não feche o Rustinho"), "a tela pede o contrário do que está fazendo")
        verify(!le("em andamento"), "PERGUNTOU no lugar de fechar")
        compare(pedidos("backup_ao_fechar"), 0)
        Sistema.terminar(d.erro || "")
        tryVerify(fechou, 3000, "PEDIDO_PERDIDO")
        compare(pedidos("backup_ao_fechar"), d.copias, "COPIA")
    }
    function test_fechar_guardando_a_loja_antiga() {
        Sistema.antiga = true
        Sistema.terminar("Esta loja é de antes da Beta.")
        w.comecarLojaNova()
        tryVerify(() => le("Guardando a loja antiga…"), 2000)
        w.close()
        passar(300)
        verify(!fechou(), "INTERROMPEU a guarda da loja antiga")
        verify(le("Fechando o Rustinho…"), "FECHANDO")
        Sistema.terminarGuarda("")
        tryVerify(fechou, 3000, "PEDIDO_PERDIDO")
        compare(Sistema.aberturas, 1, "abriu a loja nova depois do pedido de fechar")
    }
    // Com os dados sendo atualizados, o andamento não toma o lugar do que a pessoa precisa saber.
    function test_fechar_com_os_dados_sendo_atualizados() {
        Sistema.andamento = "Conferindo a cópia de segurança"
        tryVerify(() => le("Conferindo a cópia de segurança"), 2000)
        w.close()
        tryVerify(() => le("Ele fecha sozinho assim que terminar de abrir. Nada se perde."), 1000, "ANDAMENTO_TAPOU")
        verify(le("Conferindo a cópia de segurança"))
        verify(le("Fechando o Rustinho…"))
        Sistema.terminar("")
        tryVerify(fechou, 3000)
    }
    function test_sem_pedido_abre_como_sempre() {
        comLoja()
        passar(300)
        verify(!fechou())
        verify(!le("Fechando"))
        w.close()
        tryVerify(fechou, 3000)
        compare(pedidos("backup_ao_fechar"), 1)
    }
    // A abertura que nem começou não avisa o fim: a janela não pode ficar presa à espera dele.
    function test_abertura_que_nao_comecou_nao_prende() {
        Sistema.rodando = false
        w.close()
        tryVerify(() => le("Há uma operação em andamento"), 2000, "PRESA")
        passar(300)
        clicar("Fechar agora")
        tryVerify(fechou, 3000, "PRESA")
    }

    // ---- a tela troca com uma pergunta aberta ----
    function perguntarSeFecha() {
        comLoja()
        Api.ativo = "entrar"
        Sistema.rodando = true
        w.close()
        tryVerify(() => le("Há uma operação em andamento"), 2000)
        passar(300)
        verify(!fechou())
        Api.ativo = ""
        Sistema.rodando = false
    }
    function test_pergunta_de_fechar_e_a_tela_troca() {
        perguntarSeFecha()
        estado.usuario = {id: "u1", nome: "Ana", gerente: true}
        w.entrou()
        tryVerify(fechou, 3000, "PEDIDO_PERDIDO")
        compare(pedidos("backup_ao_fechar"), 1)
    }
    function test_pergunta_de_fechar_e_o_codigo_de_recuperacao() {
        perguntarSeFecha()
        estado.usuario = {id: "u1", nome: "Ana", gerente: true}
        codigo = "ABCD-EFGH-JKLM-NPQR-STUV"
        w.entrou()
        tryVerify(() => le("Você anotou o código de recuperação?"), 3000, "CODIGO_PERDIDO")
        passar(600)
        verify(!fechou(), "CODIGO_PERDIDO: fechou sem a pessoa ver o código")
        clicar("Fechar mesmo assim")
        tryVerify(fechou, 3000)
    }
    function test_codigo_se_desistir_de_fechar_data() {
        return [{tag:"backup", pergunta:"A cópia de segurança não foi feita"},
                {tag:"mudanca", pergunta:"Há mudanças sem salvar"},
                {tag:"gravacao", pergunta:"Há uma operação em andamento"}]
    }
    function test_codigo_se_desistir_de_fechar(d) {
        comLoja()
        estado.usuario = {id:"u1", nome:"Ana", gerente:true}
        codigo = "ABCD-EFGH-JKLM-NPQR-STUV"
        w.entrou()
        tryVerify(() => le("ABCD"), 3000)
        if (d.tag === "backup") Api.respostas.backup_ao_fechar = {ok:false, erro:"Indisponível"}
        if (d.tag === "mudanca") verify(pilha().push(telaAlterada))
        if (d.tag === "gravacao") Api.ativo = "entrar"
        w.close()
        tryVerify(() => le("Você anotou o código de recuperação?"), 2000)
        passar(300)
        clicar("Fechar mesmo assim")
        tryVerify(() => le(d.pergunta), 2500, "FALTOU A SEGUNDA PERGUNTA")
        if (d.tag === "backup") verify(le("Indisponível"), "FALTOU O MOTIVO")
        passar(300)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !le(d.pergunta), 2000)
        passar(300)
        verify(!fechou())
        verify(le("ABCD"), "CODIGO_PERDIDO ao desistir de fechar")
        compare(pedidos("codigo_de_recuperacao_ver"), 1)
        compare(pedidos("codigo_de_recuperacao_anotado"), 0)
        w.close()
        tryVerify(() => le("Você anotou o código de recuperação?"), 2000)
    }
    // A pergunta do código também é a de fechar: a tela que troca não a tira da frente.
    function test_pergunta_do_codigo_e_a_tela_troca() {
        comLoja()
        estado.usuario = {id: "u1", nome: "Ana", gerente: true}
        codigo = "ABCD-EFGH-JKLM-NPQR-STUV"
        w.entrou()
        tryVerify(() => le("ABCD"), 3000)
        w.close()
        tryVerify(() => le("Você anotou o código de recuperação?"), 3000)
        passar(300)
        verify(w.trocarPara("TelaInicio"))
        tryVerify(() => le("Você anotou o código de recuperação?"), 2000, "PEDIDO_PERDIDO: a pergunta não voltou")
        passar(400)
        verify(!fechou(), "CODIGO_PERDIDO")
        verify(!le("A tela mudou"), "AVISO_A_TOA")
    }
    // A pergunta de fechar já teve resposta; a que veio depois não é um pedido de fechar.
    function test_outra_pergunta_depois_da_de_fechar() {
        perguntarSeFecha()
        keyClick(Qt.Key_Escape)
        tryVerify(() => !le("Há uma operação em andamento"), 2000)
        w.confirmar("Excluir a peça?", "", "Excluir", () => ++feitos, "perigo")
        passar(300)
        verify(w.trocarPara("TelaInicio"))
        tryVerify(() => le("A tela mudou antes da sua resposta em “Excluir a peça?"), 2000, "CALADA")
        passar(600)
        verify(!fechou(), "FECHOU_SOZINHO")
        compare(feitos, 0)
    }
    // O recado do que acabou de terminar ("Backup restaurado") é lido antes de o Rustinho fechar.
    function test_pergunta_de_fechar_espera_o_recado() {
        perguntarSeFecha()
        w.avisar("Backup de ontem restaurado. Entre de novo.", "ok")
        verify(w.trocarPara("TelaEntrar"))
        passar(1500)
        verify(!fechou(), "FECHOU_SEM_LER")
        verify(le("Backup de ontem restaurado."))
        tryVerify(fechou, 8000, "PEDIDO_PERDIDO")
        compare(pedidos("backup_ao_fechar"), 1)
    }
    // Como o Api de verdade: a operação que termina grava ("gravou") antes de o retorno avisar e trocar a tela. A gravação
    // não responde a pergunta de fechar (o caminho inteiro, com o Api de verdade, em qml_abrir_e_fechar_gravacao.py).
    function test_pergunta_de_fechar_e_a_gravacao_que_termina() {
        perguntarSeFecha()
        Api.gravou()
        w.avisar("Backup de ontem restaurado. Entre de novo.", "ok")
        verify(w.trocarPara("TelaEntrar"))
        tryVerify(fechou, 8000, "PEDIDO_PERDIDO")
        compare(pedidos("backup_ao_fechar"), 1)
    }
    // O fim da operação pergunta outra coisa no lugar da de fechar (como o "Este computador não foi aprovado" da
    // identidade nova): o pedido de fechar não some calado; vale depois que a pessoa responde a outra.
    function aprovacaoNoLugar() {
        w.confirmar("Este computador não foi aprovado", "Peça a aprovação a quem cuida da loja.", "Entendi",
                    () => ++feitos, "principal")
        tryVerify(() => le("Este computador não foi aprovado"), 2000)
        verify(!le("Há uma operação em andamento"))
    }
    function test_pergunta_de_fechar_trocada_por_outra() {
        perguntarSeFecha()
        aprovacaoNoLugar()
        passar(600)
        verify(!fechou(), "FECHOU_SEM_RESPOSTA")
        clicar("Entendi")
        tryVerify(fechou, 3000, "PEDIDO_PERDIDO")
        compare(feitos, 1)
        compare(pedidos("backup_ao_fechar"), 1)
    }
    function test_pergunta_de_fechar_trocada_e_a_tela_troca() {
        perguntarSeFecha()
        aprovacaoNoLugar()
        verify(w.trocarPara("TelaEntrar"))
        tryVerify(() => le("A tela mudou antes da sua resposta em “Este computador não foi aprovado”. Nada foi feito."),
                  2000, "CALADA")
        passar(1200)
        verify(!fechou(), "FECHOU_SEM_LER: o recado da pergunta que ficou sem resposta não foi lido")
        tryVerify(fechou, 8000, "PEDIDO_PERDIDO")
        compare(feitos, 0)
        compare(pedidos("backup_ao_fechar"), 1)
    }
    // A pessoa pediu para fechar de novo e, desta vez, desistiu: o pedido acabou.
    function test_pergunta_de_fechar_trocada_e_a_pessoa_desiste() {
        perguntarSeFecha()
        aprovacaoNoLugar()
        Api.ativo = "entrar"
        Sistema.rodando = true
        w.close()
        tryVerify(() => le("Há uma operação em andamento"), 2000)
        Api.ativo = ""
        Sistema.rodando = false
        keyClick(Qt.Key_Escape)
        tryVerify(() => !le("Há uma operação em andamento"), 2000)
        passar(800)
        verify(!fechou(), "FECHOU_DEPOIS_DE_DESISTIR")
        compare(pedidos("backup_ao_fechar"), 0)
    }
    // O pedido refeito por cima da pergunta de fechar ainda aberta é o que vale: a pessoa desistiu dele.
    function test_pergunta_de_fechar_pedida_duas_vezes_e_a_pessoa_desiste() {
        perguntarSeFecha()
        Api.ativo = "entrar"
        Sistema.rodando = true
        w.close()
        passar(300)
        verify(le("Há uma operação em andamento"))
        Api.ativo = ""
        Sistema.rodando = false
        keyClick(Qt.Key_Escape)
        tryVerify(() => !le("Há uma operação em andamento"), 2000)
        passar(800)
        verify(!fechou(), "FECHOU_DEPOIS_DE_DESISTIR")
        compare(pedidos("backup_ao_fechar"), 0)
    }
    Component { id: telaAlterada; Item { property bool alterado: true } }
    function test_pergunta_de_fechar_e_depois_a_do_que_nao_foi_salvo() {
        comLoja()
        verify(pilha().push(telaAlterada))
        Api.ativo = "entrar"
        Sistema.rodando = true
        w.close()
        tryVerify(() => le("Há uma operação em andamento"), 2000)
        Api.ativo = ""
        Sistema.rodando = false
        w.close()
        tryVerify(() => le("Há mudanças sem salvar"), 2000, "SEM_A_PERGUNTA")
        keyClick(Qt.Key_Escape)
        tryVerify(() => !le("Há mudanças sem salvar"), 2000, "PERGUNTOU_DE_NOVO depois de a pessoa desistir")
        passar(800)
        verify(!le("Há mudanças sem salvar"), "PERGUNTOU_DE_NOVO depois de a pessoa desistir")
        verify(!fechou(), "FECHOU_COM_MUDANCA")
    }
    // Gravou com uma pergunta aberta, e outra tomou o lugar dela: na outra, nada foi feito.
    function test_pergunta_nova_no_lugar_comeca_sem_nada_feito() {
        comLoja()
        w.confirmar("Excluir a peça?", "", "Excluir", () => ++feitos, "perigo")
        tryVerify(() => le("Excluir a peça?"), 2000)
        Api.gravou()
        w.confirmar("Apagar a conta?", "", "Apagar", () => ++feitos, "perigo")
        tryVerify(() => le("Apagar a conta?"), 2000)
        verify(w.trocarPara("TelaInicio"))
        tryVerify(() => le("A tela mudou antes da sua resposta em “Apagar a conta?”. Nada foi feito."), 2000, "PROMETEU")
        compare(feitos, 0)
    }
    // Com o Rustinho ainda trabalhando, o recado pede uma conferência: fica até o clique. Os outros só contam o que houve.
    function test_o_recado_que_pede_para_conferir_fica_data() { return [{tag: "trabalhando", sim: true}, {tag: "parado", sim: false}] }
    function test_o_recado_que_pede_para_conferir_fica(d) {
        w.confirmar("Excluir a peça?", "", "Excluir", () => ++feitos, "perigo")
        passar(300)
        Sistema.rodando = d.sim
        verify(w.trocarPara("TelaInicio"))
        // A operação pode acabar entre a frase e o aviso: vale o que a frase diz.
        Sistema.rodando = false
        const fila = w.avisosDoAbismo
        const recado = () => fila.vivas().map(c => fila.dizer(c)).find(a => a.texto.indexOf("A tela mudou") === 0)
        tryVerify(() => !!recado(), 2000, "CALADA")
        compare([recado().texto.indexOf("Confira se foi feito") > 0, recado().tipo], [d.sim, d.sim ? "acao" : "info"])
        fila.esvaziar()
    }
    function test_pergunta_de_fechar_respondida_com_nao() {
        perguntarSeFecha()
        keyClick(Qt.Key_Escape)
        tryVerify(() => !le("Há uma operação em andamento"), 2000)
        verify(w.trocarPara("TelaInicio"))
        passar(600)
        verify(!fechou(), "fechou depois de a pessoa desistir")
        verify(!le("A tela mudou"))
    }
    // A pessoa não aceitou perder nada: sem a resposta, o Rustinho continua aberto e diz que nada foi feito.
    function test_pergunta_do_que_se_perde_nao_fecha_sozinha() {
        comLoja()
        verify(pilha().push(telaQueFalha))
        w.close()
        tryVerify(() => le("Alterações não guardadas"), 2000)
        verify(w.trocarPara("TelaEntrar"))
        tryVerify(() => le("A tela mudou antes da sua resposta em “Alterações não guardadas”. Nada foi feito."), 2000, "CALADA")
        passar(500)
        verify(!fechou(), "FECHOU_COM_PERDA")
    }
    Component { id: telaQueFalha; Item { property bool rascunhoFalhou: false; function guardarRascunhoAgora() { rascunhoFalhou = true } } }

    function test_outras_perguntas_data() {
        return [{tag: "sim ou não", titulo: "Excluir a peça?", abrir: () => w.confirmar("Excluir a peça?", "", "Excluir", () => ++feitos, "perigo")},
                {tag: "ainda aparecendo", titulo: "Excluir a peça?", logo: true,
                 abrir: () => w.confirmar("Excluir a peça?", "", "Excluir", () => ++feitos, "perigo")},
                {tag: "senha do gerente", titulo: "Senha do gerente", semPoder: true, abrir: () => w.comGerente("precos", () => ++feitos, () => ++feitos)},
                {tag: "motivo", titulo: "Estornar?", abrir: () => {
                    pilha().push(telaComMotivo)
                    findChild(pilha().currentItem, "motivoDaTela").perguntar("Estornar?", "", "Estornar", () => { ++feitos; return {ok: true} })
                }},
                {tag: "duas versões", titulo: "O cadastro mudou", abrir: () => w.escolherDoRascunho(
                    [{chave: "nome", rotulo: "Nome", agora: "A", anotado: "B"}], () => ++feitos, () => ++feitos)}]
    }
    function test_outras_perguntas(d) {
        comLoja()
        verify(w.trocarPara("TelaInicio"))
        if (d.semPoder)
            Api.respostas.permissao = {ok: true, dados: {pode: false}}
        d.abrir()
        if (!d.logo)
            passar(500)
        verify(w.trocarPara("TelaEntrar"))
        tryVerify(() => le("A tela mudou antes da sua resposta em “" + d.titulo), 2000, "CALADA " + d.tag)
        verify(le("Nada foi feito."))
        passar(400)
        compare(feitos, 0, "RESPONDEU no lugar da pessoa")
        compare(w.janelinhasAbertas.length, 0)
        verify(!naTela(i => i.objectName === "fundoDaJanelinha"), "FICOU_ABERTA sobre a tela nova")
        verify(!fechou())
    }
    // ---- as perguntas que são da própria tela ----
    function daTela(titulo) {
        const vistos = new Set(), fila = [pilha().currentItem]
        while (fila.length) {
            const o = fila.pop()
            if (!o || vistos.has(o))
                continue
            vistos.add(o)
            if (o.titulo === titulo && typeof o.open === "function")
                return o
            for (const lista of [o.data, o.children, o.contentData])
                for (let i = 0; lista && i < lista.length; ++i)
                    fila.push(lista[i])
        }
        return null
    }
    function oAviso() { return w.avisosDoAbismo.ativo ? w.avisosDoAbismo : null }
    function abrirPerguntaDaTela(d) {
        comLoja()
        estado.usuario = {id: "u1", nome: "Ana", gerente: true}
        w.entrou()
        w.abrir(d.tela, d.props || {})
        tryVerify(() => telaAtual(d.tela), 2000)
        // O título da pergunta recebe o número depois que a ficha abre.
        if (d.tela === "TelaVenda")
            tryVerify(() => pilha().currentItem.v?.numero === "9", 2000)
        const p = daTela(d.titulo)
        verify(p, "sem a pergunta " + d.titulo)
        p.open()
        tryVerify(() => p.opened, 2000)
        passar(200)
    }
    function test_sessao_acaba_com_a_pergunta_da_tela_data() {
        return [{tag: "cancelar a venda", tela: "TelaVenda", props: {vendaId: "v1"}, titulo: "Cancelar a venda 9?"},
                {tag: "sair da OS", tela: "TelaOrdem", titulo: "Sair da OS?"},
                {tag: "senha do gerente", tela: "TelaConfiguracoes", props: {secao: "loja"}, titulo: "Senha do gerente"}]
    }
    function test_sessao_acaba_com_a_pergunta_da_tela(d) {
        failOnWarning(/Unable to assign|TypeError|ReferenceError/)
        Api.respostas.venda_abrir = {ok: true, dados: {id:"v1", tipo:"venda", situacao:"concluida", numero:"9",
            criadoEm:"2026-12-20T10:12:00", vendedor:"Ana", caixa:"Caixa 1", cliente:"", clienteId:"",
            vencido:false, validade:"", motivoCancelamento:"", observacoes:"",
            itens:[{codigo:"PE-1", descricao:"Peça teste", quantidade:"1", unidade:"un", preco:"1,00", desconto:"0,00", total:"1,00"}],
            subtotal:"1,00", desconto:"0,00", total:"1,00", troco:"0,00", pagamentos:[{nome:"Dinheiro", valor:"1,00"}],
            parcelas:[], devolucoes:[], cheques:[]}}
        abrirPerguntaDaTela(d)
        estado.usuario = null
        Api.sessaoEncerrada("Seu usuário foi desativado.")
        tryVerify(() => telaAtual("TelaEntrar"), 3000)
        // Num recado só, que fica até a pessoa tocar: o de trás se perderia quando alguém entrasse.
        tryVerify(() => oAviso() && oAviso().texto === "Seu usuário foi desativado. A tela mudou antes da sua resposta em “" + d.titulo + "”. Nada foi feito.",
                  2000, "CALADA " + d.tag)
        passar(300)
        compare(oAviso().tipo, "erro")
        compare(oAviso().total, 1, "repetiu o recado")
    }
    // Uma por cima da outra: um recado só, com as duas. A fila do aviso guarda no máximo 3.
    function test_uma_pergunta_por_cima_da_outra() {
        abrirPerguntaDaTela({tela: "TelaOrdem", titulo: "Sair da OS?"})
        Api.respostas.permissao = {ok: true, dados: {pode: false}}
        w.comGerente("precos", () => ++feitos, () => ++feitos)
        passar(200)
        verify(w.trocarPara("TelaEntrar"))
        tryVerify(() => oAviso() && oAviso().texto === "A tela mudou antes da sua resposta em “Sair da OS?” e em “Senha do gerente”. Nada foi feito.",
                  2000, "CALADA")
        compare(oAviso().total, 1)
        compare(feitos, 0)
    }
    // Com a gravação da janelinha ainda rodando, "Nada foi feito" poderia ser mentira.
    function test_a_tela_troca_com_a_gravacao_rodando() {
        comLoja()
        w.confirmar("Lançar a NF 42?", "", "Lançar", () => ++feitos)
        passar(200)
        Sistema.rodando = true
        verify(w.trocarPara("TelaInicio"))
        tryVerify(() => oAviso() && oAviso().texto === "A tela mudou com o Rustinho ainda trabalhando em “Lançar a NF 42?”. Confira se foi feito antes de repetir.",
                  2000, "PROMETEU")
        Sistema.rodando = false
    }
    // Desistir de fechar vale também para o pedido que esperava o recado passar.
    function test_desistiu_enquanto_o_recado_passava() {
        perguntarSeFecha()
        w.avisar("Backup de ontem restaurado. Entre de novo.", "ok")
        verify(w.trocarPara("TelaEntrar"))
        passar(300)
        Api.ativo = "entrar"
        Sistema.rodando = true
        w.close()
        tryVerify(() => le("Há uma operação em andamento"), 2000)
        passar(300)
        Api.ativo = ""
        Sistema.rodando = false
        keyClick(Qt.Key_Escape)
        tryVerify(() => !oAviso(), 14000)
        passar(600)
        verify(!fechou(), "FECHOU depois de a pessoa desistir")
        verify(!le("Há uma operação em andamento"))
    }
    // O núcleo só avisa a queda uma vez: sem a resposta, a pergunta do Início volta para a mesma pessoa.
    function test_continuar_de_onde_parou_volta_data() { return [{tag: "a mesma pessoa", quem: "u1", volta: true}, {tag: "outra pessoa", quem: "u2", volta: false}] }
    function test_continuar_de_onde_parou_volta(d) {
        comLoja()
        const lista = Api.respostas.trabalho_listar
        const daQueda = Object.assign({}, lista.dados, {meus: [{id: "t1", titulo: "Venda"}], deixadosNaQueda: ["t1"]})
        Api.respostas.trabalho_listar = {ok: true, dados: daQueda}
        Api.respostas.trabalho_queda_vista = () => {
            Api.respostas.trabalho_listar = {ok: true, dados: Object.assign({}, daQueda, {deixadosNaQueda: []})}
            return {ok: true, dados: null}
        }
        estado.usuario = {id: "u1", nome: "Ana", gerente: true}
        w.entrou()
        tryVerify(() => le("quando o Rustinho fechou"), 2000)
        Api.sessaoEncerrada("Entre de novo.")
        estado.usuario = null
        tryVerify(() => telaAtual("TelaEntrar"), 3000)
        estado.usuario = {id: d.quem, nome: "Ana", gerente: true}
        w.entrou()
        tryVerify(() => telaAtual("TelaInicio"), 2000)
        passar(300)
        compare(!!le("quando o Rustinho fechou"), d.volta, "CALADA")
        if (!d.volta)
            return
        // Respondida, ela não volta mais.
        tryVerify(() => !w.descartandoClique, 2000)
        waitForRendering(w.contentItem, 500)
        passar(700)
        const naoAgora = achar(pilulas("quando o Rustinho fechou")[0], i => i.text === "Agora não" && typeof i.clicked === "function")
        verify(naoAgora, "sem o botão Agora não")
        mouseClick(naoAgora)
        tryVerify(() => !le("quando o Rustinho fechou"), 1000, "o clique não chegou")
        Api.sessaoEncerrada("Entre de novo.")
        tryVerify(() => telaAtual("TelaEntrar"), 3000)
        w.entrou()
        tryVerify(() => telaAtual("TelaInicio"), 2000)
        passar(300)
        verify(!le("quando o Rustinho fechou"), "VOLTOU_RESPONDIDA")
    }
    function test_pergunta_respondida_nao_avisa() {
        comLoja()
        w.confirmar("Trocar de usuário?", "", "Trocar", () => { ++feitos; w.trocarPara("TelaEntrar") }, "principal")
        tryVerify(() => le("Trocar de usuário?"), 2000)
        passar(300)
        clicar("Trocar")
        compare(feitos, 1)
        passar(500)
        verify(!le("A tela mudou"), "AVISO_A_TOA")
    }

    // ---- dispensar um aviso ----
    function noticia(marca) { return pilulas("Notícia " + marca)[0] || null }
    function dispensar(marca) {
        passar(700)
        const p = noticia(marca)
        mouseClick(p, 40, p.height / 2)
    }
    function test_dispensar_so_o_que_a_pessoa_viu() {
        comLoja()
        estado.usuario = {id: "u1", nome: "Ana", gerente: true}
        w.entrou()
        avisos = [umaNoticia("l1")]
        verify(w.trocarPara("TelaInicio"))
        tryVerify(() => noticia("l1"), 2000)
        passar(700)
        avisos = [umaNoticia("l2")]     // chega entre a leitura e o gesto
        dispensar("l1")
        compare(JSON.stringify(Api.chamados.filter(c => c.cmd === "aviso_dispensar").map(c => c.dados)),
                JSON.stringify([{id: "copia_mudou", marca: "l1"}]), "MARCA")
        tryVerify(() => noticia("l2"), 2000, "NOTICIA_NOVA_SUMIU")
        dispensar("l2")
        pilha().currentItem.carregar()
        tryVerify(() => !noticia("l2"), 2000, "a que a pessoa viu e dispensou não saiu")
    }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    raise SystemExit(bancada.rodar(raiz, CENA, api=API, extras={"Sistema": SISTEMA},
                                   casos=["AbrirEFechar::" + c for c in sys.argv[2:]]))
