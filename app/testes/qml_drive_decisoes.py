"""Confirmação de uma cópia com trecho faltando e o aviso da conferência no Backup."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from qml_024_configuracoes import API, SISTEMA, bancada  # noqa: E402

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    name: "DriveDecisoes"
    when: windowShown
    width: 100; height: 100
    property var w
    property var secao
    readonly property string aviso: "Faltam mudanças. Você escolheu a cópia do dia 25/12/2026 às 12:00:00. "
        + "Só os dados salvos nela serão restaurados. Ela pode não incluir vendas feitas antes desse horário."
    readonly property string atraso: "Há pelo menos 24 horas o Rustinho tenta conferir a cópia do dia no Google Drive."

    function achar(i, teste) {
        if (teste(i))
            return i
        for (const f of i.children) {
            const r = achar(f, teste)
            if (r)
                return r
        }
        return null
    }
    function pedidos() { return Api.chamados.filter(p => p.cmd === "backup_restaurar") }
    function botao(texto) {
        return achar(w.Overlay.overlay, i => i.visible && i.tipo !== undefined && i.text === texto)
    }
    function clicar(texto) {
        tryVerify(() => !!botao(texto) && !w.descartandoClique && w.janelinhasAbertas.some(j => j.opened))
        mouseClick(botao(texto))
        tryVerify(() => w.janelinhasAbertas.length === 0)
    }
    function init() {
        Api.chamados = []
        Api.respostas = {
            permissao: {ok: true, dados: {pode:true}},
            menu: {ok: true, dados: {todos: []}}, avisos_do_dia: {ok: true, dados: []},
            usuarios_listar: {ok: true, dados: []}, vales_abertos: {ok: true, dados: []},
            backup_ler: {ok: true, dados: {
                rclone: true, reconectar: false, loteErro: "", fazendo: "", sincronizacao: false,
                drive: true, driveNaVersao: true, nuvem: true, temSenha: true, pasta: "/x", pastaPadrao: "/x",
                hora: "18:00", dias: "30", lista: [], ocupado: false, interrompida: null,
                situacao: {nuvemErro: "", nuvemUltimo: "", erro: "", ultimo: "", ultimoTamanho: 0},
                protecao: {nivel: "critico", pendentes: 0}, avisoConferencia: atraso
            }},
            backup_restaurar: d => d.confirmarCopia
                ? {ok: false, campo: "senha", erro: "Confira a senha."}
                : {ok: false, campo: "confirmarCopia:" + pedidos().length, erro: aviso}
        }
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.width = 1280; w.height = 900
        w.showNormal()
        Api.esperaTerminou()
        w.estado = {usuario: {id: "u", nome: "Ana", gerente: true}, loja: "Loja", caixa: "Caixa 1"}
        const alerta = Api.respostas.backup_ler
        Api.respostas.backup_ler = {ok: true, dados: Object.assign({}, alerta.dados, {
            protecao: {nivel: "em_dia", pendentes: 0}, avisoConferencia: null
        })}
        secao = Qt.createQmlObject("import rustinho; SecaoBackup { width: 900 }", w.contentItem)
        compare(secao.b.protecao.nivel, "em_dia")
        const timer = Array.from(secao.resources).find(t => t && t.repeat && t.interval === 30000)
        Api.respostas.backup_ler = alerta
        if (timer)
            timer.interval = 50
        w.requestActivate()
    }
    function cleanup() { w.visible = false; w.destroy(); wait(20) }
    function test_beta_sem_drive_nao_promete_a_versao_em_uso() {
        const dados = Object.assign({}, secao.b, {
            driveNaVersao: false, drive: false, nuvem: false, rclone: false,
            avisoConferencia: null, protecao: {nivel: "normal", pendentes: 0}
        })
        Api.respostas.backup_ler = {ok: true, dados: dados}
        secao.b = dados
        const tem = t => !!achar(secao, i => i.visible && i.text && String(i.text).includes(t))
        tryVerify(() => tem("O Google Drive está indisponível nesta Beta. As cópias continuam neste computador e no pen drive."))
        verify(tem("No Google Drive: indisponível nesta Beta"))
        verify(!tem("volta na versão 0.9.20"))
    }
    function test_aviso_vermelho_sem_inventar_vendas() {
        const timer = Array.from(secao.resources).find(t => t && t.repeat && t.interval === 50)
        verify(!!timer && timer.running, "Falta a releitura da conferência a cada 30 segundos")
        secao.campos.hora.texto = "19:28"
        const linha = () => achar(secao, i => i.visible && i.text && String(i.text).includes(atraso))
        tryVerify(() => !!linha())
        compare(linha().color, Tema.vermelho)
        verify(Api.chamados.some(p => p.cmd === "backup_ler" && p.dados && p.dados.soProtecao === true && p.dados.semRenovar === true))
        compare(secao.campos.hora.texto, "19:28")
        verify(!linha().text.includes("0 mudanças"))
        secao.campos.hora.texto = "19:28"
        const original = Api.respostas.backup_ler
        const erro = "Um gerente precisa conectar de novo."
        const reconectar = () => achar(secao, i => i.visible && i.text === "Reconectar ao Google Drive")
        verify(!reconectar())
        Api.respostas.backup_ler = {ok: true, dados: {
            protecao: original.dados.protecao, avisoConferencia: atraso,
            loteErro: erro, reconectar: true, nuvemErro: ""
        }}
        tryVerify(() => !!linha() && linha().text.includes(erro) && !!reconectar())
        compare(secao.campos.hora.texto, "19:28")
        compare(secao.b.pasta, "/x")
        const envio = "2026-12-25T15:42:00Z"
        const mensagem = t => achar(secao, i => i.visible && i.text === t)
        const espera = "No Google Drive: esperando o primeiro envio"
        verify(!!mensagem(espera))
        Api.respostas.backup_ler = {ok: true, dados: {
            avisoConferencia: null, protecao: {nivel: "em_dia", pendentes: 0},
            loteErro: "", reconectar: false, nuvemErro: "", nuvemUltimo: envio, diariaConfirmada: true
        }}
        tryVerify(() => !linha())
        tryVerify(() => !reconectar())
        compare(secao.b.loteErro, "")
        compare(secao.b.situacao.nuvemUltimo, envio)
        tryVerify(() => !!mensagem("No Google Drive: enviado " + secao.quando(envio)))
        verify(!mensagem(espera))
        const enviado = "No Google Drive: enviado " + secao.quando(envio)
        compare(mensagem(enviado).parent.children[0].color, Tema.verdeEscuro)
        Api.respostas.backup_ler.dados.diariaConfirmada = false
        const pendente = "No Google Drive: aguardando confirmação da cópia do dia"
        tryVerify(() => !!mensagem(pendente))
        compare(mensagem(pendente).parent.children[0].color, Tema.apagado)
        verify(!mensagem(enviado))
        compare(secao.b.situacao.nuvemUltimo, envio)
        Api.respostas.backup_ler.dados.diariaConfirmada = true
        tryVerify(() => !!mensagem(enviado))
        Api.respostas.backup_ler = original
        original.dados.avisoConferencia = null
        original.dados.protecao = {nivel: "em_dia", pendentes: 0}
        original.dados.situacao.nuvemUltimo = envio
        verify(!!achar(secao, i => i.visible && i.text && String(i.text).includes("Proteção contínua: em dia")))
        compare(secao.campos.hora.texto, "19:28")
        secao.campos.hora.texto = "18:00"
    }
    function test_conexao_exige_recibo_para_anunciar_envio() {
        const anterior = Api.respostas.backup_ler
        const cartao = w.avisosDoAbismo
        verify(!!cartao)
        const hora = secao.campos.hora.texto
        secao.campos.hora.texto = "19:31"
        for (const [recibo, erro] of [[false, "O Rustinho vai fazer outra cópia."], [false, ""], [true, ""]]) {
            Api.respostas.backup_ler = {ok: true, dados: Object.assign({}, anterior.dados, {
                diariaConfirmada: recibo,
                situacao: Object.assign({}, anterior.dados.situacao, {
                    nuvemErro: erro, nuvemUltimo: "2026-12-25T12:00:00Z"
                })
            })}
            secao.conectando = true
            secao.estavaOcupado = true
            secao.carregar()
            verify(cartao.ativo)
            compare(cartao.texto, recibo ? "Google Drive conectado. O backup mais novo já foi para lá."
                                         : "Google Drive conectado.")
            const enviado = achar(secao, i => i.visible && i.text && String(i.text).startsWith("No Google Drive: enviado "))
            compare(!!enviado, recibo)
            compare(secao.campos.hora.texto, "19:31")
            cartao.esvaziar()
        }
        Api.respostas.backup_ler = anterior
        secao.campos.hora.texto = hora
        secao.carregar()
    }
    function abrirAviso() {
        secao.perguntarRestaurar({nome: "caixa/diarias/dia.rbk", nuvem: true, quando: "25/12/2026 12:05"})
        clicar("Continuar")
        const senha = achar(secao, i => i.senha === true && i.rotulo !== undefined && i.entrada !== undefined)
        verify(!!senha)
        senha.texto = "1111"
        senha.confirmado()
        tryVerify(() => !!botao("Manter dados atuais") && w.janelinhasAbertas.some(j => j.opened))
        return senha
    }
    function conferirDesistencia() {
        tryCompare(w, "descartandoClique", false)
        compare(secao.ofertaCopia, "")
        compare(pedidos().length, 1)
    }
    function test_esc_descarta_pergunta() {
        abrirAviso()
        keyClick(Qt.Key_Escape)
        tryVerify(() => w.janelinhasAbertas.length === 0)
        conferirDesistencia()
    }
    function test_sair_descarta_uma_vez() {
        abrirAviso()
        secao.visible = false
        keyClick(Qt.Key_Escape)
        tryVerify(() => w.janelinhasAbertas.length === 0)
        conferirDesistencia()
    }
    function test_ocupado_guarda_aceite_ate_nova_tentativa() {
        const senha = abrirAviso()
        Api.respostas.backup_restaurar = {ok:false, campo:"copiaOcupada", erro:"Tem um backup em andamento."}
        clicar("Restaurar a cópia")
        tryVerify(() => pedidos().length === 2 && !secao.restaurando)
        passar(300)
        compare(pedidos().length, 2, "não pode repetir sozinho")
        senha.confirmado()
        tryVerify(() => pedidos().length === 3 && !secao.restaurando)
        compare(pedidos()[2].dados.confirmarCopia, "confirmarCopia:1")
        verify(secao.aoEsc())
        compare(secao.ofertaCopia, "")
    }
    function test_manter_e_depois_confirmar() {
        const copia = {nome: "caixa/diarias/dia.rbk", nuvem: true, quando: "25/12/2026 12:05"}
        secao.perguntarRestaurar(copia)
        clicar("Continuar")
        const senha = achar(secao, i => i.senha === true && i.rotulo !== undefined && i.entrada !== undefined)
        verify(!!senha)
        senha.texto = "1111"
        senha.confirmado()
        tryVerify(() => !!botao("Manter dados atuais"))
        compare(pedidos().length, 1)
        compare(w.janelinhasAbertas[0].mensagem, aviso)
        verify(!w.janelinhasAbertas[0].enterConfirma && !secao.restaurando)
        secao.campos.hora.texto = "19:27"
        clicar("Manter dados atuais")
        conferirDesistencia()
        passar(250)
        compare(pedidos().length, 1)
        compare(senha.texto, "1111")
        compare(secao.campos.hora.texto, "19:27")
        compare(secao.pedirSenhaDe.nome, copia.nome)
        senha.confirmado()
        passar(250)
        compare(pedidos().length, 1, "a troca sairia da tela com ajustes por salvar")
        compare(secao.campos.hora.texto, "19:27")
        secao.campos.hora.texto = "18:00"
        senha.confirmado()
        tryVerify(() => !!botao("Restaurar a cópia"))
        compare(pedidos().length, 2)
        verify(!pedidos()[1].dados.confirmarCopia)
        clicar("Restaurar a cópia")
        tryVerify(() => pedidos().length === 3 && !secao.restaurando)
        const d = pedidos()[2].dados
        compare(d.confirmarCopia, "confirmarCopia:2")
        compare(d.arquivo, copia.nome)
        verify(d.nuvem)
        compare(d.senha, "1111")
        compare(senha.texto, "1111")
        compare(senha.erro, "Confira a senha.")
    }
}
"""

if __name__ == "__main__":
    raise SystemExit(bancada.rodar(Path(__file__).resolve().parents[2], CENA, api=API, extras={"Sistema":SISTEMA}))
