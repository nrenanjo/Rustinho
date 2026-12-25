#!/usr/bin/env python3
"""O pedido de fechar e as perguntas sem resposta, pelo caminho de verdade da gravação: o `app/base/Api.qml` de verdade, que
avisa "gravou" antes de devolver a resposta à tela. Só o núcleo (Sistema) é de mentira.

- uma operação demorada (restaurar o backup, trazer notas) termina com a pergunta de fechar aberta: o pedido de fechar não se
  perde, nem quando a tela troca depois (o Rustinho fecha quando o recado "Backup … restaurado" passa);
- a janelinha de onde algo foi gravado e que continua aberta ("Unidade" depois de apagar uma unidade, "Metas" depois de
  salvar): quando a tela troca, o recado não diz "Nada foi feito", e também não some calado;
- a marca vale só para aquela abertura: reaberta sem gravar nada, ela volta a dizer "Nada foi feito".

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_abrir_e_fechar_gravacao.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

# Como a ponte: devolve o texto da resposta; o demorado solta a trava e avisa o fim na mesma hora.
SISTEMA = """pragma Singleton
import QtQuick
QtObject {
    signal guardou(string erro, string pasta)
    signal aberto(string erro)
    signal salvou(int pedido, string resposta)
    signal terminou(int pedido, string resposta)
    signal consultado(string canal, int pedido, string resposta)
    property bool rodando: false
    property int n: 0
    property var respostas: ({})
    property var chamados: []
    property string andamento: ""
    function ocupado() { return rodando }
    function responder(cmd, d) {
        chamados.push(cmd)
        const r = respostas[cmd]
        return typeof r === "function" ? r(d) : (r !== undefined ? r : {ok: false, erro: "Prova"})
    }
    function chamar(cmd, json) { return JSON.stringify(responder(cmd, JSON.parse(json))) }
    function chamar_demorado(cmd, json) { chamados.push(cmd); n += 1; rodando = true; return n }
    function consultar(canal, cmd, json) { n += 1; return n }
    function cancelar_aperto(p) {}
    function arquivo_local(u) { return String(u).replace("file://", "") }
    function abrir_em_segundo_plano() { rodando = true }
    function comecar_loja_nova() { rodando = true; return true }
    function acabarAbrir(erro) { rodando = false; aberto(erro) }
    function acabarDemorado(resposta) { rodando = false; terminou(n, JSON.stringify(resposta)) }
    function loja_de_antes_da_beta() { return false }
    function atualizacao_falhou() { return false }
    function dados_de_versao_mais_nova() { return false }
    function movimento_reduzido_sistema() { return true }
    function excluir_da_captura(ligar) { return true }
    function anotar_desenho(api) {}
    function fazendo() { return andamento }
    function desenhos_do_print() { return "" }
}
"""

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "AbrirEFecharGravacao"
    when: windowShown
    width: 200; height: 100
    property var w: null
    property var estado: null

    function init() {
        estado = {primeiraVez: false, usuario: {id: "u1", nome: "Ana", papel: "gerente", gerente: true}, tema: "dely", loja: "Loja",
                  caixa: "Caixa 1", validadeOrcamento: 7}
        Sistema.chamados = []
        Sistema.rodando = false
        Sistema.respostas = {
            estado: () => ({ok: true, dados: teste.estado}),
            usuarios_entrada: {ok: true, dados: []},
            menu: {ok: true, dados: {todos: [{id: "pecas", titulo: "Peças", descricao: "As peças", icone: "pecas", disponivel: true,
                                              fixo: false, podeFixar: true}]}},
            avisos_do_dia: {ok: true, dados: []},
            trabalho_listar: {ok: true, dados: {meus: [], deOutroCaixa: [], deUsuariosDesativados: [], deixadosNaQueda: [],
                                                outrosAtivos: {usuariosComTrabalho: 0, totalTrabalhos: 0}}},
            permissao: {ok: true, dados: {pode: true}}, backup_ao_fechar: {ok: true, dados: null},
            codigo_de_recuperacao_ver: {ok: true, dados: null},
            trabalho_fechamento_avaliar: d => ({ok: true, dados: d.comandoAtivo
                ? {emAndamento: true, titulo: "Há uma operação em andamento", explicacao: "Ela ainda não terminou.", textoSair: "Fechar agora"}
                : {emAndamento: false}}),
            unidades_listar: {ok: true, dados: [{sigla: "UN", descricao: "Unidade", fracionada: false, padrao: true},
                                                {sigla: "CX", descricao: "Caixa", fracionada: false, padrao: false}]},
            unidade_uso: {ok: true, dados: {pecas: 0}},
            unidade_apagar: {ok: true, dados: {lista: [{sigla: "UN", descricao: "Unidade", fracionada: false, padrao: true}], pecas: 0}},
            usuarios_listar: {ok: true, dados: []},
            dre_metas: {ok: true, dados: []},
            dre_meta_salvar: {ok: true, dados: [{periodo: "mes", indicador: "faturamento", vendedorId: "", valor: 1000}]}
        }
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        verify(w)
        w.showNormal()
        w.width = 1280
        w.height = 760
        wait(60)
        Sistema.acabarAbrir("")
        tryVerify(() => telaAtual("TelaEntrar"), 3000)
        tryVerify(() => !le("Abrindo o Rustinho"), 2000)
    }
    function cleanup() {
        w.visible = false
        w.destroy()
        w = null
        wait(20)
    }

    function achar(item, quer, todos) {
        if (!item || (!todos && (!item.visible || item.opacity === 0)))
            return null
        if (quer(item))
            return item
        for (const f of item.children) {
            const r = achar(f, quer, todos)
            if (r)
                return r
        }
        return null
    }
    function naTela(quer) { return achar(w.contentItem, quer) || achar(w.Overlay.overlay, quer) }
    function le(texto) { return naTela(i => typeof i.text === "string" && i.text.indexOf(texto) >= 0) }
    function pilha() { return achar(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined) }
    function telaAtual(nome) { return String(pilha().currentItem).indexOf(nome) === 0 }
    function fechou() { return !w.visible }
    function pedidos(cmd) { return Sistema.chamados.filter(c => c === cmd).length }
    function oAviso() { return achar(w.contentItem, i => i.objectName === "cartaoDoAviso", true) }
    // Os recados da tela que mudou, no aviso e na fila dele.
    function recados() {
        const a = oAviso()
        return (a.ativo ? [a.texto] : []).concat(a.fila.map(f => f.texto)).filter(x => x.indexOf("A tela mudou") >= 0)
    }
    function entrar() {
        w.entrou()
        tryVerify(() => telaAtual("TelaInicio"), 3000)
        passar(300)
    }
    function apertarOX() {
        w.close()
        tryVerify(() => le("Há uma operação em andamento"), 2000, "sem a pergunta de fechar")
        passar(300)
        verify(!fechou(), "fechou com a operação rodando")
    }
    function secaoBackup(item) {
        if (!item)
            return null
        if (item.restaurar !== undefined && item.restaurando !== undefined)
            return item
        for (const f of item.children) {
            const r = secaoBackup(f)
            if (r)
                return r
        }
        return null
    }

    // ---- o pedido de fechar e a operação demorada que grava ----
    // Restaurar o backup, com o X no meio: o fim da restauração grava, avisa e troca a tela; o Rustinho fecha depois do recado.
    function test_restauracao_com_o_X_data() { return [{tag: "pela tela"}, {tag: "pela chamada"}] }
    function test_restauracao_com_o_X(d) {
        Sistema.respostas.backup_restaurar = {ok: true, dados: {reabrir: false, conferido: true}}
        Sistema.respostas.backup_estado = {ok: false, erro: "Prova"}
        Sistema.respostas.backup_listar = {ok: false, erro: "Prova"}
        entrar()
        if (d.tag === "pela tela") {
            verify(w.trocarPara("TelaConfiguracoes"))
            tryVerify(() => achar(w.contentItem, i => i.verBackup !== undefined && i.secao !== undefined), 2000)
            achar(w.contentItem, i => i.verBackup !== undefined && i.secao !== undefined).secao = "backup"
            tryVerify(() => secaoBackup(pilha().currentItem), 2000, "sem a seção do backup")
            secaoBackup(pilha().currentItem).restaurar({nome: "x", caminho: "x", quando: "ontem", nuvem: false}, "")
        } else {
            w.chamarGerenteDemorado("backup_restaurar", {arquivo: "x", nuvem: false, senha: ""}, "Restaurando o backup…", r => {
                if (r.ok) {
                    w.avisar("Backup de ontem restaurado. Entre de novo.", "ok")
                    w.atualizarEstado()
                    w.trocarPara("TelaEntrar")
                }
            })
        }
        tryVerify(() => pedidos("backup_restaurar") === 1, 2000)
        apertarOX()
        Sistema.acabarDemorado({ok: true, dados: {reabrir: false, conferido: true}})
        tryVerify(() => telaAtual("TelaEntrar"), 2000)
        passar(1000)
        verify(!fechou(), "FECHOU_SEM_LER o recado da restauração")
        verify(le("Backup de ontem restaurado. Entre de novo."))
        tryVerify(fechou, 8000, "PEDIDO_PERDIDO: a restauração terminou e o Rustinho ficou aberto")
        compare(pedidos("backup_ao_fechar"), 1, "COPIA")
        compare(recados(), [], "recado de uma pergunta que era o pedido de fechar")
    }
    // Trazer notas (gravação demorada que não troca a tela), com o X no meio: a pergunta de fechar continua sendo um pedido
    // de fechar quando a sessão acaba depois.
    function test_importacao_com_o_X() {
        Sistema.respostas.compra_importar = {ok: true, dados: {importadas: 1}}
        entrar()
        let voltou = null
        Api.gravarDemorado("compra_importar", {arquivos: ["/prova/nota.xml"]}, "Trazendo as notas…", r => { voltou = r.ok })
        apertarOX()
        Sistema.acabarDemorado({ok: true, dados: {importadas: 1}})
        compare(voltou, true)
        passar(300)
        verify(le("Há uma operação em andamento"), "a pergunta de fechar sumiu sem resposta")
        verify(!fechou())
        estado.usuario = null
        Api.sessaoEncerrada("Seu usuário foi desativado.")
        tryVerify(() => telaAtual("TelaEntrar"), 3000)
        tryVerify(fechou, 6000, "PEDIDO_PERDIDO: a gravação respondeu a pergunta de fechar no lugar da pessoa")
        compare(pedidos("backup_ao_fechar"), 1, "COPIA")
    }

    // ---- a janelinha de onde algo foi gravado ----
    function janelinhaDeProva(tipo) {
        const caixa = Qt.createQmlObject("import QtQuick; import rustinho; Item { property var janela; property alias j: j; "
                                         + tipo + " { id: j } }", w.contentItem)
        caixa.janela = w
        return caixa.j
    }
    function trocar() {
        const a = oAviso()
        a.fila = []
        a.ativo = false
        verify(w.trocarPara("TelaEntrar"))
        wait(100)
        return recados()
    }
    // Apagar uma unidade pela confirmação, por cima da "Unidade": a unidade foi apagada de dentro dela.
    function test_unidade_apagada() {
        entrar()
        const u = janelinhaDeProva("EscolherUnidade")
        u.abrirCom("UN", "")
        tryVerify(() => u.opened, 2000)
        u.pedirApagar("CX")
        const confirmacao = findChild(u, "apagarUnidade")
        tryVerify(() => confirmacao.opened, 2000)
        u.apagar("CX", "")
        compare(pedidos("unidade_apagar"), 1)
        tryVerify(() => !confirmacao.opened, 2000)
        verify(u.opened)
        compare(trocar(), ['A tela mudou antes de você terminar em "Unidade". Nada foi feito além do que você já tinha confirmado.'],
                "PROMETEU que nada foi feito depois de apagar a unidade")
    }
    // Reaberta sem gravar nada, ela volta a dizer "Nada foi feito".
    function test_unidade_reaberta() {
        entrar()
        const u = janelinhaDeProva("EscolherUnidade")
        u.abrirCom("UN", "")
        tryVerify(() => u.opened, 2000)
        u.pedirApagar("CX")
        const confirmacao = findChild(u, "apagarUnidade")
        tryVerify(() => confirmacao.opened, 2000)
        u.apagar("CX", "")
        tryVerify(() => !confirmacao.opened, 2000)
        u.close()
        tryVerify(() => !u.opened, 2000)
        u.abrirCom("UN", "")
        tryVerify(() => u.opened, 2000)
        compare(trocar(), ['A tela mudou antes da sua resposta em "Unidade". Nada foi feito.'], "MARCA_FICOU de outra abertura")
    }
    // "Metas" salva e continua aberta: o que vier depois, sem salvar, não some calado.
    function test_metas_salva_e_continua_aberta() {
        entrar()
        const m = janelinhaDeProva("MetasDre")
        m.abrir()
        tryVerify(() => m.opened, 2000)
        let salvou = false
        m.salvar("mes", "faturamento", "", 1000, () => { salvou = true })
        verify(salvou)
        compare(pedidos("dre_meta_salvar"), 1)
        verify(m.opened)
        compare(trocar(), ['A tela mudou antes de você terminar em "Metas". Nada foi feito além do que você já tinha confirmado.'],
                "CALADA depois de salvar")
    }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    API = (raiz / "app/base/Api.qml").read_text(encoding="utf-8")
    raise SystemExit(bancada.rodar(raiz, CENA, api=API, extras={"Sistema": SISTEMA},
                                   casos=["AbrirEFecharGravacao::" + c for c in sys.argv[2:]]))
