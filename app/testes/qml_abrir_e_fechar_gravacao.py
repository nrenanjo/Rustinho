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
    // Na tela, ou num aviso do abismo (ele fica fora das telas, na raiz da janela).
    function le(texto) {
        let raiz = w.contentItem
        while (raiz.parent) raiz = raiz.parent
        return achar(raiz, i => typeof i.text === "string" && i.text.indexOf(texto) >= 0)
            || w.avisosDoAbismo.vivas().some(c => w.avisosDoAbismo.dizer(c).texto.indexOf(texto) >= 0)
    }
    function pilha() { return achar(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined) }
    function telaAtual(nome) { return String(pilha().currentItem).indexOf(nome) === 0 }
    function fechou() { return !w.visible }
    function pedidos(cmd) { return Sistema.chamados.filter(c => c === cmd).length }
    function oAviso() { return w.avisosDoAbismo }
    // Os recados da tela que mudou, no aviso e na fila dele.
    function recados() {
        const a = oAviso()
        return a.vivas().map(c => a.dizer(c).texto).filter(x => x.indexOf("A tela mudou") >= 0)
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

    function apertarBotao(texto) {
        const b = naTela(i => i.text === texto && typeof i.clicked === "function")
        verify(b, "botão ausente: " + texto)
        b.clicked()
    }
    function test_fechamento_recusado_data() {
        return [{tag:"tentar de novo"}, {tag:"sair sem copia"}, {tag:"continuar trabalhando"},
                {tag:"sair sem copia depois de liberar a ponte"}]
    }
    function test_fechamento_recusado(d) {
        entrar()
        Sistema.respostas.lembranca_ler = {ok:true,dados:{de:"u1",estado:null}}
        Sistema.respostas.lembranca_guardar = {ok:true,dados:{guardado:true}}
        Sistema.respostas.os_listar = {ok:true,dados:{itens:[],contagem:{abertas:0,prontas:0,atrasadas:0}}}
        w.abrir("TelaOrdens",{})
        tryVerify(() => telaAtual("TelaOrdens") && !pilha().busy)
        const campo = naTela(i => i.busca === true && !!i.entrada)
        campo.texto = "filtro"
        const visitas = () => ServicosDaTela.visitasDeBusca("busca/TelaOrdens","u1").length
        compare(visitas(),1)
        Api.chamarDemorado("compra_importar", {}, "Importando…", () => {})
        Sistema.respostas.backup_ao_fechar = () => Sistema.rodando ? {ok:false,erro:"Aguarde."} : {ok:true}
        apertarOX()
        apertarBotao("Fechar agora")
        passar(550)
        verify(!fechou(), "a ponte recusou a saída e a janela sumiu")
        verify(!!le("Fechar sem cópia"))
        compare(visitas(),1)
        if (d.tag === "sair sem copia depois de liberar a ponte") {
            Sistema.acabarDemorado({ok:true})
            Sistema.respostas.sair = {ok:true,dados:null}
            compare(pedidos("sair"),0)
            apertarBotao("Fechar sem cópia")
            tryVerify(fechou)
            compare(pedidos("sair"),1)
            compare(visitas(),0)
        } else if (d.tag === "sair sem copia") {
            apertarBotao("Fechar sem cópia")
            tryVerify(fechou)
            Sistema.acabarDemorado({ok:true})
        } else if (d.tag === "tentar de novo") {
            Sistema.acabarDemorado({ok:true})
            apertarBotao("Tentar de novo")
            tryVerify(fechou)
            compare(visitas(),0)
        } else {
            Sistema.acabarDemorado({ok:true})
            w.requestActivate()
            tryVerify(() => w.active, 2000, "a janela da aplicação recebe o teclado")
            passar(500)
            keyClick(Qt.Key_Escape)
            tryVerify(() => !le("Fechar sem cópia"),2000,"Esc deve fechar a pergunta")
            verify(!fechou())
            const antes = pedidos("lembranca_guardar")
            campo.texto = "novo"
            compare(pedidos("lembranca_guardar"),antes+1)
        }
    }
    // ---- o pedido de fechar e a operação demorada que grava ----
    function confirmarBackup(secao, senha) {
        const copia = {nome:"x", caminho:"x", quando:"ontem", nuvem:false}
        secao.restaurar(copia, senha)
        verify(!secao.restaurando, "iniciou uma restauração sem confirmação")
        secao.perguntarRestaurar(copia)
        const continuar = () => naTela(i => i.text === "Continuar" && typeof i.clicked === "function")
        tryVerify(() => !!continuar(), 2200, "a confirmação não abriu")
        continuar().clicked()
        tryVerify(() => secao.pedirSenhaDe === copia)
        secao.restaurar(copia, senha)
    }
    function test_restaurar_encerra_consulta_data() {
        return [{tag:"restaurou", sucesso:true}, {tag:"erro anterior", sucesso:true, anterior:true},
                {tag:"perdeu acesso", sucesso:false}, {tag:"senha recusada", sucesso:false, autorizada:true}]
    }
    function prepararTelaBackup() {
        Sistema.respostas.config_ler = {ok:true, dados:{loja:"Loja", caixa:"Caixa 1", cnpj:"", uf:"", ufs:[], endereco:"", telefone:"",
            imprimirDireto:false, imprimirLocal:false, crediarioMulta:"", crediarioJuros:"", crediarioCarencia:"",
            orcamentoValidade:"30", rodapeVenda:"", rodapeOrcamento:"", rodapeOs:"", verLucro:false,
            versao:"0", pecas:0, dados:"", dispositivo:"d1", tabelas:[]}}
        Sistema.respostas.backup_ler = {ok:true, dados:{rclone:false, reconectar:false, loteErro:"", fazendo:"",
            sincronizacao:false, drive:false, driveNaVersao:false, nuvem:false, temSenha:true, pasta:"/x", pastaPadrao:"/x",
            hora:"18:00", dias:"30", lista:[], ocupado:false, situacao:{nuvemErro:"", nuvemUltimo:"", erro:"", ultimo:"",
            ultimoTamanho:0}, protecao:null, interrompida:null}}
        Sistema.respostas.lembranca_guardar = {ok:true, dados:{apagado:true}}
    }
    function test_restaurar_encerra_consulta(d) {
        prepararTelaBackup()
        entrar()
        w.abrir("TelaConfiguracoes")
        tryVerify(() => telaAtual("TelaConfiguracoes") && !pilha().busy)
        const tela = pilha().currentItem
        tela.secao = "backup"
        tryVerify(() => secaoBackup(tela), 2000)
        confirmarBackup(secaoBackup(tela), "teste")
        tryVerify(() => pedidos("backup_restaurar") === 1, 2000)
        verify(tela.completo && Api.consultasSuspensas)
        verify(!oAviso().ativo, oAviso().texto)
        if (d.anterior) {
            w.avisar("Erro anterior da tela", "erro")
            tryVerify(() => oAviso().texto === "Erro anterior da tela")
        }
        if (d.sucesso)
            estado = Object.assign({}, estado, {usuario:null, modoSeguro:true})
        Sistema.respostas.permissao = {ok:true, dados:{pode:!!d.autorizada}}
        Sistema.acabarDemorado(d.sucesso ? {ok:true, dados:{reabrir:true, conferido:true}}
                                       : {ok:false, campo:"senha", erro:"Senha recusada"})
        const negada = "Só o gerente pode abrir as configurações da loja."
        if (d.sucesso) {
            tryVerify(() => telaAtual("TelaEntrar"), 2000)
            verify(!le(negada), "recusou o acesso depois de restaurar")
            tryVerify(() => le("O backup foi restaurado. Feche e abra o Rustinho"), 2000)
            verify(!oAviso().vivas().some(c => oAviso().dizer(c).texto === negada))
        } else if (d.autorizada) {
            tryVerify(() => le("Senha recusada"), 2000)
            verify(telaAtual("TelaConfiguracoes") && tela.completo && secaoBackup(tela))
            verify(!w.backupRestaurado && !le("Backup de ontem restaurado"))
        } else {
            tryVerify(() => le(negada), 2000)
            verify(!w.backupRestaurado && !le("Backup de ontem restaurado"))
            tryVerify(() => telaAtual("TelaInicio") && !pilha().busy)
            verify(!secaoBackup(pilha().currentItem))
        }
        verify(!Api.consultasSuspensas)
    }
    // Restaurar o backup, com o X no meio: o fim da restauração grava, avisa e troca a tela; o Rustinho fecha depois do recado.
    function test_restauracao_com_o_X_data() { return [{tag: "pela tela"}, {tag: "pela chamada"}] }
    function test_restauracao_com_o_X(d) {
        Sistema.respostas.backup_restaurar = {ok: true, dados: {reabrir: false, conferido: true}}
        Sistema.respostas.backup_estado = {ok: false, erro: "Prova"}
        Sistema.respostas.backup_listar = {ok: false, erro: "Prova"}
        entrar()
        if (d.tag === "pela tela") {
            prepararTelaBackup()
            verify(w.trocarPara("TelaConfiguracoes"))
            tryVerify(() => achar(w.contentItem, i => i.verBackup !== undefined && i.secao !== undefined), 2000)
            achar(w.contentItem, i => i.verBackup !== undefined && i.secao !== undefined).secao = "backup"
            tryVerify(() => secaoBackup(pilha().currentItem), 2000, "sem a seção do backup")
            confirmarBackup(secaoBackup(pilha().currentItem), "")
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
        tryVerify(fechou, 8000, "PEDIDO_PERDIDO: a gravação respondeu a pergunta de fechar no lugar da pessoa")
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
        oAviso().esvaziar()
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
        compare(trocar(), ['A tela mudou antes de você terminar em “Unidade”. Nada foi feito além do que você já tinha confirmado.'],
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
        compare(trocar(), ['A tela mudou antes da sua resposta em “Unidade”. Nada foi feito.'], "MARCA_FICOU de outra abertura")
    }
    property var copia: null
    function prepararGuarda() {
        copia = null
        Sistema.respostas.trabalho_abrir = () => ({ok: true, dados: copia})
        Sistema.respostas.trabalho_guardar = d => {
            const resumo = {id: "r1", tipo: d.tipo, alvoId: d.alvoId, resumoSha256: "versao-da-tela"}
            copia = {resumo: resumo, estado: d.estado, anotado: d.anotar}
            return {ok: true, dados: resumo}
        }
        Sistema.respostas.trabalho_concluir = () => {
            copia = null
            return {ok: true, dados: {removido: true}}
        }
        Sistema.respostas.trabalho_descartar = () => {
            copia = null
            return {ok: true, dados: {descartado: true}}
        }
    }
    function aberta(titulo) { return w.janelinhasAbertas.find(j => j.titulo === titulo && j.opened) }
    function campoDe(j, rotulo) {
        return achar(j.contentItem, i => (rotulo === "Meta" ? ["Meta (R$)", "Meta (%)", "Meta (vendas)"].includes(i.rotulo) : i.rotulo === rotulo) && (i.indice !== undefined || i.texto !== undefined), true)
    }
    function anotar(j) {
        j.retornar()
        tryVerify(() => !!naTela(i => i.objectName === "dialogoOutro"), 2000, "faltou Anotar")
        naTela(i => i.objectName === "dialogoOutro").clicked()
        tryVerify(() => !j.opened && copia !== null && copia.anotado, 2000)
    }

    function test_p1_perda_de_acesso_data() {
        const casos = []
        for (const a of ["resultados", "financeiro"])
            for (const m of ["normal", "falha", "direto"])
                casos.push({tag: a + "_" + m, acao: a, modo: m})
        return casos
    }
    function test_p1_perda_de_acesso(d) {
        estado.usuario = {id: "u1", nome: "Ana", papel: "caixa", gerente: false}
        entrar()
        prepararGuarda()
        let permitida = true
        let prolongou = false
        const metas = d.acao === "resultados"
        Sistema.respostas.permissao = p => {
            if (p.acao === d.acao && !permitida && !p.semRenovar) prolongou = true
            return {ok: true, dados: {pode: p.acao !== d.acao || permitida}}
        }
        Sistema.respostas.usuarios_listar = {ok: true, dados: [{id: "v", nome: "Vendedor", ativo: true}]}
        Sistema.respostas.categorias = {ok: true, dados: [{id: "k", tipo: "despesa", nome: "Luz", ativo: true}]}
        let j
        if (metas) {
            j = janelinhaDeProva("MetasDre")
            j.abrir()
        } else {
            w.abrir("TelaFinanceiro", {secao: "pagar"})
            const botao = () => naTela(i => i.text === "Categorias" && typeof i.clicked === "function")
            tryVerify(() => !!botao() && !pilha().busy, 3000)
            botao().clicked()
            tryVerify(() => !!aberta("Categorias"))
            j = aberta("Categorias")
        }
        tryVerify(() => j.opened)
        const valor = metas ? "12,35" : "Anotação"
        const campo = () => metas ? campoDe(j, "Meta") :
            achar(j.contentItem, i => i.dica === "Nova categoria" && i.texto !== undefined, true)
        const gravar = Sistema.respostas.trabalho_guardar
        if (d.modo === "falha")
            Sistema.respostas.trabalho_guardar = () => ({ok: false, erro: "Sem espaço"})
        const abrir = () => { if (metas) j.abrir(); else j.abrirCom() }
        if (d.modo === "direto") {
            j.close()
            tryVerify(() => !j.visible)
            const n = pedidos("trabalho_abrir")
            permitida = false
            abrir()
            verify(!j.visible, "janela abriu sem acesso à área")
            compare(pedidos("trabalho_abrir"), n)
            return
        }
        campo().texto = valor
        permitida = false
        Api.conferirConsultas()
        verify(!j.visible || (!j.contentItem.enabled && !campo().visible),
               "Dados ainda disponíveis sem autorização")
        compare(pedidos(metas ? "dre_meta_salvar" : "categoria_salvar"), 0)
        verify(!prolongou, "A conferência não pode prolongar a liberação")
        if (d.modo === "falha") {
            compare(copia, null)
            Sistema.respostas.trabalho_guardar = gravar
        } else {
            tryVerify(() => !j.visible)
            verify(copia !== null)
            compare(metas ? copia.estado.valor : copia.estado.nova, valor)
        }
        permitida = true
        Api.conferirConsultas()
        if (!j.visible) abrir()
        tryVerify(() => j.opened && campo().visible)
        compare(campo().texto, valor)
    }

    function test_p1_metas_outra_sessao() {
        entrar()
        prepararGuarda()
        const porPessoa = {}
        const guardar = Sistema.respostas.trabalho_guardar
        Sistema.respostas.trabalho_guardar = d => {
            const retorno = guardar(d)
            retorno.dados.id = "r-" + estado.usuario.id
            porPessoa[estado.usuario.id] = copia
            return retorno
        }
        Sistema.respostas.trabalho_abrir = () => ({ok: true, dados: porPessoa[estado.usuario.id] || null})
        const m = janelinhaDeProva("MetasDre")
        function abrirComo(id, valor) {
            if (estado.usuario.id !== id) {
                verify(w.trocarPara("TelaEntrar"))
                tryVerify(() => !m.visible, 1500, "Metas continua aberta depois de ir para a entrada")
                estado.usuario = {id: id, nome: id, papel: "caixa", gerente: false}
                entrar()
            }
            m.abrir()
            tryVerify(() => m.opened, 1500, "Metas não abriu para " + id)
            compare(campoDe(m, "Meta").texto, valor)
        }
        abrirComo("u1", "")
        campoDe(m, "Meta").texto = "1,11"
        abrirComo("u2", "")
        campoDe(m, "Meta").texto = "2,22"
        abrirComo("u1", "1,11")
        compare(m.guardaDoPainel.rascunhoId, "r-u1")
        compare(porPessoa.u2.estado.valor, "2,22")
        compare(pedidos("trabalho_guardar"), 2)
        compare(pedidos("dre_meta_salvar"), 0)
    }

    function test_p1_metas_troca_antes_da_pausa() {
        entrar()
        prepararGuarda()
        const v = {id: "v", nome: "Bia", ativo: true}
        Sistema.respostas.usuarios_listar = {ok: true, dados: [v]}
        const m = janelinhaDeProva("MetasDre")
        m.abrir()
        tryVerify(() => m.opened)
        campoDe(m, "Período").indice = 1
        campoDe(m, "Indicador").indice = 2
        campoDe(m, "De quem").indice = 1
        campoDe(m, "Meta").texto = "012,3"
        verify(w.trocarPara("TelaEntrar"))
        verify(copia !== null)
        compare(copia.estado, {periodo: 1, indicador: 2, vendedorId: "v", valor: "012,3"})
        compare(pedidos("dre_meta_salvar"), 0)
    }

    function test_p1_metas_anotar_e_concluir() {
        entrar()
        prepararGuarda()
        const v = {id: "v", nome: "Bia", ativo: true}
        Sistema.respostas.usuarios_listar = {ok: true, dados: [v]}
        const m = janelinhaDeProva("MetasDre")
        m.abrir()
        tryVerify(() => m.opened)
        campoDe(m, "De quem").indice = 1
        tryVerify(() => copia !== null && copia.estado.vendedorId === "v", 3000)
        campoDe(m, "Meta").texto = "42,5"
        anotar(m)
        Sistema.respostas.usuarios_listar = {ok: true, dados: [{id: "c", nome: "Caio", ativo: true}, v]}
        w.retomarTrabalho(copia.resumo)
        tryVerify(() => !!aberta("Metas"), 3000)
        const deVolta = aberta("Metas")
        compare(campoDe(deVolta, "De quem").indice, 2)
        compare(campoDe(deVolta, "Meta").texto, "42,5")
        compare(pedidos("dre_meta_salvar"), 0)
        let pedido
        Sistema.respostas.dre_meta_salvar = d => { pedido = d; copia = null; return {ok: true, dados: []} }
        achar(deVolta.contentItem, i => i.text === "Salvar meta" && typeof i.clicked === "function").clicked()
        compare(pedidos("dre_meta_salvar"), 1)
        compare(pedido.trabalhoId, "r1")
        compare(pedido.resumoEsperado, "versao-da-tela")
        verify(!!pedido.chaveOperacao)
        compare(campoDe(deVolta, "Meta").texto, "")
        compare(copia, null)
    }

    function test_p1_vendedor_ausente_nao_vira_meta_da_loja() {
        entrar()
        prepararGuarda()
        const m = janelinhaDeProva("MetasDre")
        copia = {resumo: {id: "r1", tipo: "janelinha", alvoId: "dre_meta_salvar"},
                 estado: {periodo: 1, indicador: 0, vendedorId: "fora", valor: "90"}}
        m.abrir()
        tryVerify(() => m.opened)
        achar(m.contentItem, i => i.text === "Salvar meta" && typeof i.clicked === "function").clicked()
        compare(pedidos("dre_meta_salvar"), 0)
        compare(campoDe(m, "Meta").texto, "90")
        compare(copia.estado.vendedorId, "fora")
    }

    function test_p1_metas_esc_so_fecha_depois_de_descartar() {
        entrar()
        prepararGuarda()
        const m = janelinhaDeProva("MetasDre")
        m.abrir()
        tryVerify(() => m.opened)
        campoDe(m, "Meta").texto = "39"
        verify(w.guardarRascunhosDaPilha())
        keyClick(Qt.Key_Escape)
        const descartar = () => naTela(i => i.text === "Descartar" && typeof i.clicked === "function")
        tryVerify(() => !!descartar())
        Sistema.respostas.trabalho_descartar = {ok: false, erro: "Tente de novo."}
        descartar().clicked()
        tryCompare(m, "erro", "Tente de novo.")
        verify(m.opened)
        compare(copia.estado.valor, "39")
        Sistema.respostas.trabalho_descartar = () => { copia = null; return {ok: true, dados: {descartado: true}} }
        m.retornar()
        tryVerify(() => !!descartar())
        descartar().clicked()
        tryVerify(() => !m.opened)
        compare(copia, null)
        compare(pedidos("dre_meta_salvar"), 0)
    }

    function test_p1_metas_sem_espaco() {
        entrar()
        prepararGuarda()
        const m = janelinhaDeProva("MetasDre")
        m.abrir()
        tryVerify(() => m.opened)
        campoDe(m, "Meta").texto = "55"
        verify(w.guardarRascunhosDaPilha())
        Sistema.respostas.trabalho_guardar = {ok: false, erro: "Não deu para gravar: o disco está cheio. Libere espaço neste computador e tente de novo."}
        campoDe(m, "Meta").texto = "556,"
        verify(!w.guardarRascunhosDaPilha())
        verify(m.opened)
        compare(campoDe(m, "Meta").texto, "556,")
        verify(m.erro.includes("disco está cheio"))
        compare(copia.estado.valor, "55")
        compare(pedidos("dre_meta_salvar"), 0)
    }

    function test_p1_renomear_nao_reativa_categoria() {
        entrar()
        prepararGuarda()
        const luz = {id: "k", tipo: "despesa", nome: "Luz", ativo: false}
        Sistema.respostas.categorias = {ok: true, dados: [luz]}
        copia = {resumo: {id: "r1", tipo: "janelinha", alvoId: "categoria_salvar"},
                 estado: {nova: "", edicoes: {k: {nomeVisto: "Luz", nome: "Energia"}}}}
        let pedido
        Sistema.respostas.categoria_salvar = d => { pedido = d; return {ok: true, dados: "k"} }
        w.retomarTrabalho(copia.resumo)
        tryVerify(() => !!aberta("Categorias"), 3000)
        const j = aberta("Categorias")
        const campo = () => achar(j.contentItem, i => i.texto === "Energia" && typeof i.editado === "function")
        tryVerify(() => !!campo())
        const nome = campo()
        nome.confirmado()
        compare(pedidos("categoria_salvar"), 1)
        compare(pedido.nome, "Energia")
        verify(!("ativo" in pedido))
        compare(pedido.nomeVisto, "Luz")
    }

    function test_p1_segunda_pergunta_data() {
        return [{tag: "Manter"}, {tag: "Escolher outro lugar"}, {tag: "Anotar"}]
    }
    function test_p1_segunda_pergunta(d) {
        entrar()
        w.requestActivate()
        let resposta = ""
        w.confirmar("Primeira pergunta", "Escolha.", "Continuar com a operação anterior", () => resposta = "anterior")
        tryVerify(() => !!aberta("Primeira pergunta"))
        const pergunta = aberta("Primeira pergunta")
        waitForRendering(pergunta.contentItem)
        const perigosa = () => resposta = "Desfazer"
        if (d.tag === "Manter")
            w.confirmarComManter("Segunda pergunta", "Escolha.", "Desfazer", perigosa, "perigo")
        else if (d.tag === "Anotar")
            pergunta.perguntarComAnotar("Segunda pergunta", "Escolha.", perigosa, () => resposta = d.tag)
        else
            w.confirmarComOutro("Segunda pergunta", "Escolha.", "Desfazer", perigosa, d.tag, () => resposta = d.tag)
        compare(aberta("Segunda pergunta"), pergunta)
        const botao = texto => naTela(i => i.text === texto && typeof i.clicked === "function")
        const principal = botao(d.tag)
        const risco = botao(d.tag === "Anotar" ? "Descartar" : "Desfazer")
        verify(principal && risco)
        fuzzyCompare(principal.x + principal.width, principal.parent.width, 1,
                     "O botão principal ainda está na posição da pergunta anterior")
        verify(principal.x >= risco.x + risco.width || risco.x >= principal.x + principal.width
               || Math.abs(principal.y - risco.y) >= principal.height,
               "A segunda pergunta abriu com as ações sobrepostas")
        mouseClick(principal)
        tryVerify(() => !pergunta.opened)
        compare(resposta, d.tag === "Manter" ? "" : d.tag)
    }

    function test_p1_categoria_com_clique_data() {
        return [{tag: "Anotar"}, {tag: "Descartar"}, {tag: "Salvar"}]
    }
    function test_p1_categoria_com_clique(d) {
        entrar()
        prepararGuarda()
        Sistema.respostas.categorias = {ok: true, dados: [{id: "k", tipo: "despesa", nome: "Luz", ativo: true}]}
        let pedido
        Sistema.respostas.categoria_salvar = p => { pedido = p; return {ok: true, dados: {id: "k", rascunho: null}} }
        w.abrir("TelaFinanceiro", {secao: "pagar"})
        w.requestActivate()
        tryCompare(w, "active", true)
        const botao = texto => naTela(i => i.text === texto && typeof i.clicked === "function")
        tryVerify(() => !!botao("Categorias") && !pilha().busy)
        passar(500)
        mouseClick(botao("Categorias"))
        tryVerify(() => !!aberta("Categorias"))
        const j = aberta("Categorias")
        const campo = () => achar(j.contentItem, i => i.texto === "Luz" && i.entrada)
        tryVerify(() => !!campo())
        const e = campo().entrada
        // O botão Colar ocupa a esquerda. Clique dentro da área de texto.
        assentar(e, 20)
        verify(e.width > e.leftPadding + e.rightPadding)
        mouseClick(e, e.leftPadding + (e.width - e.leftPadding - e.rightPadding) / 2, e.height / 2)
        tryCompare(e, "activeFocus", true)
        keyClick(Qt.Key_End)
        keyClick("x")
        compare(e.text, "Luzx")
        assentar(e, 20)
        if (d.tag === "Salvar") {
            const marcar = achar(j.contentItem, i => i.checked === true && typeof i.toggled === "function")
            verify(marcar)
            mouseClick(marcar)
            compare(pedidos("categoria_salvar"), 0)
            const salvar = achar(j.contentItem, i => i.text === "Salvar" && typeof i.clicked === "function")
            verify(salvar)
            mouseClick(salvar)
            tryVerify(() => pedidos("categoria_salvar") === 1)
            compare(pedido.nome, "Luzx")
            compare(pedido.ativo, false)
            compare(pedido.trabalhoId, "r1")
            compare(pedido.resumoEsperado, "versao-da-tela")
            compare(j.guardaDoPainel.rascunhoId, "")
            compare(pedidos("trabalho_concluir"), 0)
            return
        }
        mouseClick(achar(j.contentItem, i => i.text === "Pronto" && typeof i.clicked === "function"))
        compare(pedidos("categoria_salvar"), 0)
        tryVerify(() => !!aberta("Descartar alterações?"))
        verify(botao("Anotar") && botao("Descartar"))
        const anotarAgora = botao("Anotar")
        const descartarAgora = botao("Descartar")
        verify(anotarAgora.x >= descartarAgora.x + descartarAgora.width
               || descartarAgora.x >= anotarAgora.x + anotarAgora.width
               || Math.abs(anotarAgora.y - descartarAgora.y) >= anotarAgora.height,
               "Anotar e Descartar estão no mesmo lugar ao abrir")
        mouseClick(botao(d.tag))
        tryVerify(() => !j.opened)
        compare(pedidos("categoria_salvar"), 0)
        if (d.tag === "Anotar") {
            verify(copia.anotado)
            compare(copia.estado.edicoes.k.nome, "Luzx")
        } else {
            compare(copia, null)
        }
    }

    function test_p1_categorias_anotar_e_salvar_so_uma() {
        entrar()
        prepararGuarda()
        Sistema.respostas.categorias = {ok: true, dados: [{id: "k", tipo: "despesa", nome: "Luz", ativo: true}]}
        let pedido
        Sistema.respostas.categoria_salvar = d => {
            pedido = d
            copia.estado.nova = ""
            return {ok: true, dados: {id: "n", rascunho: copia.resumo}}
        }
        w.abrir("TelaFinanceiro", {secao: "pagar"})
        const botao = () => naTela(i => i.text === "Categorias" && typeof i.clicked === "function")
        tryVerify(() => !!botao() && !pilha().busy, 3000)
        botao().clicked()
        tryVerify(() => !!aberta("Categorias"))
        const j = aberta("Categorias")
        const nova = p => achar(p.contentItem, i => i.dica === "Nova categoria" && i.texto !== undefined)
        const nome = p => achar(p.contentItem, i => i.texto === "Luz" && typeof i.editado === "function")
        tryVerify(() => !!nome(j))
        const campo = nome(j)
        campo.texto = "Energia"
        campo.editado()
        nova(j).texto = "Peças e serviços "
        anotar(j)
        compare(copia.estado.edicoes.k.nomeVisto, "Luz")
        verify(!("ativo" in copia.estado.edicoes.k))
        w.retomarTrabalho(copia.resumo)
        tryVerify(() => !!aberta("Categorias"), 3000)
        const voltou = aberta("Categorias")
        tryVerify(() => !!achar(voltou.contentItem, i => i.texto === "Energia"))
        compare(nova(voltou).texto, "Peças e serviços ")
        compare(pedidos("categoria_salvar"), 0)
        nova(voltou).confirmado()
        compare(pedidos("categoria_salvar"), 1)
        compare(pedido.trabalhoId, "r1")
        compare(pedido.resumoEsperado, "versao-da-tela")
        compare(copia.estado.nova, "")
        compare(copia.estado.edicoes.k.nome, "Energia")
        nova(voltou).texto = "Entrega"
        const restante = {id: "r1", resumoSha256: "depois-de-criar"}
        Sistema.respostas.categoria_salvar = {ok: true, dados: {id: "nova", rascunho: restante}}
        nova(voltou).confirmado()
        compare(nova(voltou).texto, "")
        compare(voltou.edicoes.k.nome, "Energia")
        compare(Api.comResumo("categoria_salvar", {trabalhoId: "r1"}).resumoEsperado, "depois-de-criar")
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
        compare(trocar(), ['A tela mudou antes de você terminar em “Metas”. Nada foi feito além do que você já tinha confirmado.'],
                "CALADA depois de salvar")
    }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    API = (raiz / "app/base/Api.qml").read_text(encoding="utf-8")
    raise SystemExit(bancada.rodar(raiz, CENA, api=API, extras={"Sistema": SISTEMA},
                                   casos=["AbrirEFecharGravacao::" + c for c in sys.argv[2:]]))
