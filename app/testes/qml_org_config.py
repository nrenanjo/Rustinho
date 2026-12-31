#!/usr/bin/env python3
"""Dev4. Arrumação, teclado e ações no programa com a loja fictícia da T049.

Use python3 -I app/testes/qml_org_config.py . [test_entrar ...].
RUSTINHO_FOTOS_ORG escolhe a pasta opcional das capturas.
"""
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import qml_024_configuracoes as config  # noqa: E402

# O Corretor registra os campos editados enquanto a janela está aberta.
API = config.API.replace("signal conferirConsultas()", """signal conferirConsultas()
    signal assuntoMudou(string assunto)
    property var _fontes: ({})
    function semChave(objeto, chave) {
        const novo = Object.assign({}, objeto)
        delete novo[chave]
        return novo
    }
""")

# Mesma janela, comandos e auxiliares da prova de preservação. Só os casos abaixo.
CENA = config.CENA.split("    function test_", 1)[0].replace("Configuracoes024", "Organizacao") + """
    property string fotos: DIRETORIO
    property var disco: ({})
    function ok(d) { return {ok: true, dados: d} }
    function preparar() {
        disco = {}
        Api.respostas.lembranca_ler = d => ok({estado: disco[d.tela] || null, de: d.acesso ? "" : "u1"})
        Api.respostas.lembranca_guardar = d => {
            disco[d.tela] = copia(d.estado)
            return ok({guardado: d.estado !== null, apagado: d.estado === null})
        }
        w.estado = {loja:"Central", caixa:"Nosso Caixa", usuario:{id:"u1", nome:"Renan", gerente:true}}
        n.config.loja = "Central"
        n.config.caixa = "Nosso Caixa"
        Tema.modoMovimento = "ligado"
    }
    function mostrar(nome, props) {
        verify(w.trocarPara(nome, props || {}))
        tryVerify(() => String(pilha().currentItem).includes(nome) && !pilha().busy)
        t = pilha().currentItem
        assentar(t, 80)
    }
    function porNome(nome) {
        const i = naTela(a => a.objectName === nome)
        verify(!!i, nome)
        return i
    }
    function escrito(texto) {
        const i = naTela(a => a.text === texto)
        verify(!!i, texto)
        return i
    }
    function caixa(i) {
        const p = i.mapToItem(t, 0, 0)
        return {x:p.x, y:p.y, fim:p.y+i.height, direita:p.x+i.width}
    }
    function inteiro(i) {
        const p = caixa(i)
        verify(i.width > 0 && i.height > 0 && p.x >= -1 && p.direita <= t.width + 1 &&
               p.y >= -1 && p.fim <= t.height + 1, i + " " + JSON.stringify(p))
    }
    function arrumacao() {
        const marca = porNome("marcaDoAcesso"), cartao = porNome("cartaoDoAcesso")
        inteiro(marca)
        inteiro(cartao)
        verify(Tema.estreito ? caixa(marca).fim <= caixa(cartao).y : caixa(marca).direita < caixa(cartao).x)
        verify(cartao.width <= Tema.medida.janelinha)
    }
    function visuais(nome, conferir, fecharAntesDaProxima) {
        for (const v of ["dely","dely_noite","cerejeira","cerejeira_noite"]) {
            Tema.tema = v
            for (const z of (v === "dely" ? [[1366,768],[1920,1080],[1024,600],[400,800]] : [[1366,768]])) {
                w.width = z[0]
                w.height = z[1]
                assentar(t, 65)
                compare(Tema.modo, v)
                compare([w.width,w.height], z)
                conferir()
                if (fotos) {
                    quadros(t, 2)
                    grabImage(w.contentItem).save(fotos + "/" + nome + "_" + v + "_" + z.join("x") + ".png")
                }
                if (fecharAntesDaProxima && v !== "cerejeira_noite")
                    fecharAntesDaProxima()
            }
        }
    }
    function test_entrar() {
        preparar()
        w.estado = {loja:"Central", caixa:"Nosso Caixa"}
        Api.respostas.usuarios_entrada = ok(["Renan","Ana","Bruno"].map((nome,i) => ({nome,id:"p"+i})))
        Api.respostas.entrar = {ok:false, erro:"Confira a senha."}
        mostrar("TelaEntrar")
        arrumacao()
        compare(t.escolhido, -1)
        keyClick(Qt.Key_Right)
        keyClick(Qt.Key_Return)
        tryCompare(t, "escolhido", 1)
        const s = campo("Senha de Ana")
        verify(s.entrada.activeFocus)
        s.texto = "exemplo"
        compare(disco.TelaEntrar, {pessoa:"p1"})
        for (let i = 1; i <= 2; ++i) {
            keyClick(Qt.Key_Return)
            tryCompare(t, "recusas", i)
        }
        verify(naTela(i => i.text && String(i.text).startsWith("Esqueceu a senha?")))
        mostrar("TelaEntrar")
        compare(t.escolhido, 1)
        compare(campo("Senha de Ana").texto, "")
        t.escolher(0)
        visuais("TelaEntrar", () => {
            arrumacao()
            const nome = porNome("pessoaDaEntrada_0"), senha = campo("Senha de Renan"), botao = escrito("Entrar")
            inteiro(nome)
            const outra = porNome("pessoaDaEntrada_1")
            verify(nome.width > Tema.medida.linhaDupla && caixa(nome).direita < caixa(outra).x)
            verify(!escrito("Renan").truncated)
            inteiro(senha)
            inteiro(botao)
            verify(caixa(nome).fim <= caixa(senha).y && caixa(senha).fim <= caixa(botao).y)
            compare(senha.width, botao.width)
        })
        disco.TelaEntrar = {pessoa:"inativo"}
        mostrar("TelaEntrar")
        compare(t.escolhido, -1)
        compare(disco.TelaEntrar, null)
    }
    function test_rascunhos() {
        preparar()
        const r = (id, tipoNome, titulo, extras) => Object.assign({id, tipo:"venda", tipoNome, titulo,
            usuarioId:"u1", atualizadoTexto:"30/12 às 09:32", resumoSha256:"prova"+id}, extras)
        const meus = [r("a","Carrinho","Marina Costa"), r("b","Peça","Filtro de óleo",{tipo:"peca", emAndamento:true})]
        const lidos = {meus, deOutroCaixa:[r("c","Pessoa","Oficina Central",{tipo:"pessoa",usuarioId:"outra"})],
            deUsuariosDesativados:[r("d","Compra","Auto Peças",{tipo:"compra", usuarioNome:"Ana",usuarioId:"u2"})],
            outrosAtivos:{usuariosComTrabalho:1,totalTrabalhos:2}}
        const abertos = [], descartes = []
        Api.respostas.trabalho_listar = () => ok(lidos)
        Api.respostas.trabalho_abrir = d => { abertos.push(d.id); return ok(null) }
        Api.respostas.trabalho_motivo_guardar = d => { meus[0].motivoDescarte = d.motivo; return ok({guardado:true}) }
        Api.respostas.trabalho_descartar = d => { descartes.push(d); return ok({}) }
        mostrar("TelaRascunhos")
        visuais("TelaRascunhos", () => {
            const a = escrito("Meus rascunhos"), b = escrito("Vieram do computador anterior")
            const c = escrito("De usuários desativados")
            inteiro(a)
            const linha = porNome("rascunho_a")
            inteiro(linha)
            verify(caixa(a).fim <= caixa(linha).y && caixa(linha).fim <= caixa(b).y && caixa(b).fim < caixa(c).y)
            for (const id of ["b","c"])
                verify(!procurar(porNome("rascunho_"+id), i => i.visible && i.text === "Descartar"))
            verify(!escrito("Carrinho · Marina Costa").truncated)
        })
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Delete)
        compare(ServicosDaTela.janelinhasAbertas.length, 0)
        keyClick(Qt.Key_Return)
        tryCompare(abertos, "length", 1)
        compare(abertos[0], "b")
        dispensar()
        keyClick(Qt.Key_Up)
        keyClick(Qt.Key_Delete)
        tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 1)
        const j = ServicosDaTela.janelinhasAbertas[0]
        tryVerify(() => j.opened)
        const m = procurar(j.contentItem, i => i.rotulo === "Motivo")
        tryVerify(() => m.entrada.activeFocus)
        m.texto = "Cliente desistiu"
        m.editado()
        tryCompare(meus[0], "motivoDescarte", m.texto)
        keyClick(Qt.Key_Return)
        compare(descartes.length, 0)
        keyClick(Qt.Key_Return)
        tryVerify(() => descartes.length === 1)
        compare(descartes[0], {id:"a", motivo:"Cliente desistiu",resumoEsperado:"provaa"})
    }
    function ladoALado(esq, dir) {
        const a = caixa(esq), b = caixa(dir)
        verify(a.x >= -1 && a.direita <= t.width + 1 && b.x >= -1 && b.direita <= t.width + 1)
        if (t.width >= 1200) {
            verify(a.direita < b.x && Math.abs(a.y - b.y) < 2, JSON.stringify([a,b]))
        } else {
            verify(a.fim < b.y, JSON.stringify([a,b]))
        }
    }
    function configurar(secao) {
        preparar()
        Object.assign(n.config, {versao:"0.9.20-dev.4",pecas:1800, dados:"/Loja/Central",uf:"SP",
            endereco:"Rua das Acácias, 156 · Centro",telefone:"(15) 5555-0123",verLucro:true,
            rodapeVenda:"Obrigado pela preferência!",rodapeOrcamento:"Valores válidos no prazo indicado.",
            rodapeOs:"Guarde este comprovante.",
            tabelas:["Revenda","Atacado","Oficina","Convênio","Especial"].map((nome,i) =>
                ({nome,numero:i+1,lucroPadrao:String(50-i*5),lucroServico:"25"}))})
        Api.respostas.crediario_exemplo = ok({valor:"100,00", extra:"2,33", total:"102,33", dentroDaTolerancia:false})
        n.config.crediarioMulta = "2"
        n.config.crediarioJuros = "1"
        n.config.crediarioCarencia = "0"
        n.permissoes.usuarios = ["Renan","Ana","Bruno"].map((nome,i) => ({nome,id:"u"+(i+1),gerente:i!==2}))
        n.permissoes.acoes = ["Cancelar venda","Estornar um recebimento","Ajustar o estoque","Restaurar uma cópia",
            "Configurações da loja","Usuários","Financeiro","Resultados"].map((nome,i) => ({nome,id:"p"+i,soGerente:i!==1}))
        abrir(secao)
    }
    function test_configuracoes() {
        configurar("loja")
        const salvar = () => naTela(i => i.text === "Salvar" && i.atalho === "F2")
        compare(salvar(), null)
        visuais("TelaConfiguracoes", () => {
            ladoALado(porNome("dadosDaLoja"), porNome("cartaoMinhaSenha"))
            inteiro(campo("Nome da loja"))
            verify(caixa(campo("Senha atual")).fim < caixa(campo("Nova senha")).y)
            verify(caixa(campo("Endereço (sai no comprovante e no orçamento)")).fim < caixa(campo("Telefone / WhatsApp")).y)
        })
        ir("vendas")
        visuais("VendasConfig", () => {
            ladoALado(porNome("tabelasDePreco"),porNome("orcamentoConfig"))
            verify(!!porNome("campoLucroServico") && !!porNome("campoLucroTabela"))
        })
        ir("receber")
        visuais("CrediarioConfig", () => {
            inteiro(campo("Multa (uma vez)"))
            verify(caixa(campo("Tolerância")).fim < caixa(escrito("Exemplo com 10 dias de atraso")).y)
            verify(escrito("R$ 102,33"))
        })
        ir("impressao")
        visuais("ImpressaoConfig", () => ladoALado(porNome("impressoraConfig"),porNome("recadosConfig")))
        ir("gerente")
        visuais("GerenteConfig", () => ladoALado(porNome("quemGerencia"),porNome("soGerente")))
        ir("sobre")
        visuais("SobreConfig", () => {
            ladoALado(porNome("versaoConfig"),porNome("computadorConfig"))
            compare(campo("Pasta dos dados").somenteLeitura, true)
            compare(campo("Código deste computador").somenteLeitura, true)
        })
        ir("loja")
        campo("Nome da loja").focar()
        keyClick(Qt.Key_End)
        keyClick(Qt.Key_A)
        tryVerify(() => salvar() !== null)
        f2()
        compare(gravados(), "config_salvar")
        tryVerify(() => !salvar())
    }
    function abrirLink(texto) {
        const link = naTela(i => i.text === texto && i.clicked)
        verify(!!link, texto)
        link.forceActiveFocus()
        keyClick(Qt.Key_Return)
        assentar(t, 60)
    }
    function test_historico() {
        Api.respostas.auditoria_listar = ok(["Renan","Ana","José"].map((usuario,i) =>
            ({quando:"30/12 às 10:2"+i,usuario,caixa:"Caixa "+(i+1),descricao:"Local alterado",detalhes:["Estante "+(i+1)]})))
        Api.respostas.troca_historico = ok({
            caixas:[{nome:"Caixa 2",sincronizadoEm:"Hoje, 10:24",vistoEm:"Hoje, 10:25"},{nome:"Caixa 3",erro:"Sem conexão"}],
            encerradas:[{oQue:"Peça 156",caixa:"Caixa 2",textoMotivo:"Código repetido",estado:"resolvida",
                criadoEm:"30/12",encerradaEm:"30/12", tentativas:2}]
        })
        configurar("historico")
        visuais("HistoricoConfig", () => {
            const a = porNome("trocaHistorico"), b = porNome("auditoriaHistorico")
            verify(caixa(a).fim < caixa(b).y)
            inteiro(escrito("Caixa 2"))
        })
        abrirLink("Pendências encerradas")
        inteiro(porNome("encerradasHistorico"))
        keyClick(Qt.Key_Escape)
        tryCompare(t, "vista", "")
        abrirLink("Ver todo o histórico")
        tryCompare(t, "vista", "Quem fez o quê")
        keyClick(Qt.Key_A)
        keyClick(Qt.Key_N)
        keyClick(Qt.Key_A)
        tryVerify(() => !!escrito("Ana") && !naTela(i => i.text === "José"))
        keyClick(Qt.Key_Escape)
        tryCompare(t, "vista", "")
        verify(!naTela(i => i.text === "José"))
    }
    function test_caixas() {
        Object.assign(n.sync, {ligado:true,meuEndereco:"Caixa 1", p4:{aprovado:true,convitesAtivos:0,retirado:false,temRaiz:true}})
        n.caixas = [{nome:"Caixa 2", texto:"Versão atual", situacao:"compativel"}]
        configurar("caixas")
        visuais("CaixasConfig", () => {
            ladoALado(porNome("sincronizacao"),porNome("segurancaDosCaixas"))
            inteiro(campo("Endereço dos outros caixas"))
        })
        editar("Endereço dos outros caixas","caixa-central")
        abrirLink("Aprovar caixa novo")
        tryVerify(() => porNome("codigoDoCaixaNovo").entrada.activeFocus)
        keyClick(Qt.Key_Return)
        tryVerify(() => porNome("nomeDoCaixaNovo").entrada.activeFocus)
        keyClick(Qt.Key_Escape)
        tryCompare(t,"vista","")
        abrirLink("Versão dos caixas")
        inteiro(escrito("Caixa 2"))
        keyClick(Qt.Key_Escape)
        tryCompare(t,"vista","")
        abrirLink("Pendências da troca de dados")
        compare(t.vista,"Pendências da troca de dados")
        keyClick(Qt.Key_Escape)
        tryCompare(t,"vista","")
        compare(t.dadosSync().enderecos,"caixa-central")
    }
    function test_acesso_config() {
        preparar()
        w.estado = {usuario:{id:"u1",nome:"Bia",gerente:false},loja:"Central",caixa:"Nosso Caixa"}
        n.gerente = false
        Api.respostas.ajustes_livres_ler = ok(n.config)
        mostrar("TelaConfiguracoes",{semGerente:true,secao:"impressao"})
        const partes = naTela(i => i.nome === "Partes das Configurações")
        compare(partes.modelo.map(i=>i.id),["impressao","aparencia","corretor","laya","sobre"])
        for (const s of ["gerente","loja","caixas","historico","backup"]) {
            t.escolherSecao(s)
            compare(t.secao,"impressao")
        }
        verify(escrito("Senha do gerente"))
        verify(!naTela(i => i.objectName === "campoCnpjLoja"))
        ir("sobre")
        verify(porNome("versaoConfig"))
    }
    function test_copiar_cnpj() {
        configurar("loja")
        const c = campo("CNPJ da loja")
        c.texto = "11.222.333/0001-81"
        porNome("rolagemDasConfiguracoes").forceActiveFocus()
        Tema.oculto = true
        tryVerify(() => c.escondido)
        const icone = porNome("campoCnpjLojaAcao")
        verify(icone.visible)
        c.acionado()
        verify(c.escondido)
        const para = campo("Telefone / WhatsApp")
        para.entrada.selectAll()
        para.entrada.paste()
        compare(para.texto,c.texto)
        Tema.oculto = false
        verify(c.mostrarCopiar)
    }
    function test_atalhos() {
        configurar("vendas")
        const antes = t
        editar("Vale por","15")
        abrirLink("Ver orçamentos")
        tryVerify(() => String(pilha().currentItem).includes("TelaOrcamentos") && !pilha().busy)
        keyClick(Qt.Key_Escape)
        tryVerify(() => pilha().currentItem===antes && !pilha().busy)
        compare(campo("Vale por").texto,"15")
        ir("gerente")
        abrirLink("Usuários")
        tryVerify(() => String(pilha().currentItem).includes("TelaUsuarios") && !pilha().busy)
    }
    function test_backup() {
        n.backup.lista = Array.from({length:12},(_,i) => ({nome:"copia"+i, caminho:"/copias/"+i,
            quando:(30-i)+"/12/2026 às 18:00", tamanho:3103120,caixa:"Central",temSenha:true,antes:i===1}))
        n.backup.situacao.ultimo = "2026-12-29T21:00:00Z"
        n.backup.situacao.ultimoTamanho = 3103120
        configurar("backup")
        visuais("SecaoBackup", () => {
            ladoALado(porNome("protecaoBackup"),porNome("ondeQuandoBackup"))
            inteiro(porNome("fazerBackupAgora"))
            verify(caixa(porNome("protecaoBackup")).fim < caixa(porNome("driveBackup")).y)
            verify(!naTela(i => i.text === "Salvar" && i.clicked))
        })
        abrirLink("Restaurar uma cópia")
        visuais("RestaurarBackup", () => {
            porNome("rolagemDasConfiguracoes").contentY = 0
            inteiro(escrito("30/12/2026 às 18:00"))
            verify(!naTela(i => i.text === "Onde e quando"))
            verify(!!naTela(i => i.text === "Restaurar" && i.clicked))
        })
        keyClick(Qt.Key_Escape)
        tryCompare(t, "listaBackup", false)
        editar("Horário do backup","19:45")
        verify(!naTela(i => i.text === "Salvar" && i.clicked && i.atalho !== "F2"))
        abrirLink("Restaurar uma cópia")
        keyClick(Qt.Key_Escape)
        tryCompare(t, "listaBackup", false)
        compare(campo("Horário do backup").texto,"19:45")
        f2()
        compare(gravados(), "backup_salvar")
        compare(n.backup.hora,"19:45")
    }
    function test_aparencia() {
        const salvos = []
        Api.respostas.aparencia_salvar = p => { salvos.push(p.tema); return ok(p) }
        configurar("aparencia")
        visuais("Aparencia", () => {
            const a = porNome("temaConfig"), b = porNome("movimentoConfig")
            verify(caixa(a).fim < caixa(b).y)
            const nomes = ["dely","dely_noite","cerejeira","cerejeira_noite"]
            for (const n of nomes) {
                const cartao = porNome("tema_"+n)
                compare(cartao.escolhido,n===Tema.modo)
                inteiro(cartao)
                verify(caixa(cartao).fim <= caixa(a).fim)
            }
        })
        porNome("tema_dely").forceActiveFocus()
        keyClick(Qt.Key_Right)
        keyClick(Qt.Key_Return)
        tryCompare(Tema,"modo","dely_noite")
        compare(salvos,["dely_noite"])
        ir("loja")
        verify(!naTela(i => i.objectName === "tema_dely"))
    }
    // Quem arrasta em cima de um tema rola a página, devagar ou depressa, e não troca o tema.
    function test_arrastar_no_tema_data() {
        const l = []
        for (const como of ["dedo", "mouse", "roda"])
            for (const passos of como === "roda" ? [1] : [8, 3])
                l.push({tag: como + "-" + passos, como, passos})
        return l
    }
    function test_arrastar_no_tema(d) {
        const salvos = []
        Api.respostas.aparencia_salvar = p => { salvos.push(p.tema); return ok(p) }
        Tema.tema = "dely"
        w.width = 400
        w.height = 480
        configurar("aparencia")
        assentar(t, 120)
        const r = porNome("rolagemDasConfiguracoes"), alvo = porNome("tema_cerejeira")
        r.contentY = Math.max(0, Math.min(alvo.mapToItem(r.contentItem, 0, 0).y - r.height / 2, r.contentHeight - r.height - 60))
        wait(60)
        const y = r.contentY, p = alvo.mapToItem(r, alvo.width / 2, alvo.height / 2)
        verify(r.contains(p) && r.contentHeight - r.height - y >= 60, "a prova não vale: " + [p.y, r.height, y, r.contentHeight])
        if (d.como === "dedo") {
            const toque = touchEvent(r)
            toque.press(1, r, p.x, p.y).commit()
            for (let i = 1; i <= d.passos; ++i) { toque.move(1, r, p.x, p.y - 80 * i / d.passos).commit(); wait(15) }
            toque.release(1, r, p.x, p.y - 80).commit()
        } else if (d.como === "mouse") {
            mousePress(r, p.x, p.y)
            for (let i = 1; i <= d.passos; ++i) mouseMove(r, p.x, p.y - 80 * i / d.passos, 15)
            mouseRelease(r, p.x, p.y - 80)
        } else {
            mouseWheel(r, p.x, p.y, 0, -240)
        }
        tryVerify(() => r.contentY - y >= 30, 1000, "NAO_ROLOU: " + (r.contentY - y))
        tryCompare(r, "moving", false, 3000)
        compare(salvos, [], "O arrasto trocou o tema")
        compare(Tema.modo, "dely")
    }
    function test_corretor() {
        const d = {ligado:true,ptBr:true,enUs:false,aprendidas:["Cruzetas","Munhão","Lonas de freio"].map(termo => ({termo,chave:termo}))}
        Api.respostas.corretor_ler = () => ok(copia(d))
        Api.respostas.corretor_salvar = p => ok(Object.assign(d,p))
        Api.respostas.corretor_esquecer = p => { d.aprendidas=d.aprendidas.filter(a=>a.chave!==p.chave); return ok({}) }
        configurar("corretor")
        visuais("SecaoCorretor", () => {
            ladoALado(porNome("idiomasCorretor"),porNome("palavrasCorretor"))
            inteiro(porNome("preferencia_ligado"))
            verify(caixa(porNome("esquecer0")).fim < caixa(porNome("esquecer1")).y)
        })
        porNome("preferencia_enUs").forceActiveFocus()
        keyClick(Qt.Key_Space)
        tryVerify(() => d.enUs)
        keyClick(Qt.Key_Tab)
        tryVerify(() => porNome("esquecer0").activeFocus)
        keyClick(Qt.Key_Return)
        tryVerify(() => d.aprendidas.length===2)
        compare(d.aprendidas[0].termo,"Munhão")
    }
    function test_laya() {
        const d = {buscas:true,assistente:true,seguir:true,disponivel:true,velocidade:"boa",aprendidas:23}
        Api.respostas.laya_ler = () => ok(copia(d))
        Api.respostas.laya_salvar = p => ok(Object.assign(d,p))
        configurar("laya")
        visuais("SecaoLaya", () => {
            ladoALado(porNome("escolhasLaya"),porNome("situacaoLaya"))
            inteiro(porNome("laya_buscas"))
            verify(caixa(porNome("laya_seguir")).fim <= caixa(porNome("comoOLayaEsta")).y)
        })
        porNome("laya_buscas").forceActiveFocus()
        keyClick(Qt.Key_Space)
        keyClick(Qt.Key_Tab)
        keyClick(Qt.Key_Space)
        keyClick(Qt.Key_Tab)
        keyClick(Qt.Key_Space)
        tryVerify(() => !d.buscas && !d.assistente && !d.seguir)
    }
    function test_comissao() {
        const itens = Array.from({length:17},(_,i) => ({tipo:"Venda",venda:2000+i,data:"26/12/2026",
            descricao:"Filtro de óleo "+i,caixa:"Central",base:"100,00",percentual:"2",comissao:"2,00"}))
        let percentual = "2"
        const pedidos = []
        Api.respostas.config_comissao_ler = d => ok({usuarioId:"u1",nome:"Renan",percentual,de:"01/12/2026",ate:"30/12/2026",
            vendas:17,comissao:"34,00",vendido:"1.700,00",totalItens:17,porPagina:8,itens:d.listaContinua ? itens : itens.slice(0,8),
            fechamentos:[{de:"01/11",ate:"30/11",valor:"243,45"}]})
        Api.respostas.config_comissao_salvar = d => { pedidos.push(d); percentual=d.percentual; return ok({}) }
        configurar("comissao")
        visuais("ComissaoConfiguracoes", () => {
            ladoALado(porNome("resumoComissao"),porNome("percentuaisComissao"))
            verify(!naTela(i => i.text === "Próxima"))
            inteiro(campo("De"))
            verify(caixa(porNome("percentuaisComissao")).fim < caixa(porNome("itensDaComissao")).y)
        })
        const a = porNome("abaComissao")
        compare(a.itens.length,17)
        const taxa = porNome("taxaVendedor")
        taxa.texto = "3"
        a.consultar("u1",0)
        compare(taxa.texto,"3")
        taxa.focar()
        keyClick(Qt.Key_Tab)
        tryVerify(() => porNome("salvarTaxa").activeFocus)
        keyClick(Qt.Key_Return)
        tryVerify(() => pedidos.length===1)
        compare(pedidos[0].anterior,"2")
        compare(pedidos[0].percentual,"3")
    }
    function test_boas_vindas() {
        preparar()
        w.estado = {}
        Api.respostas.inicio_copias = ok([])
        mostrar("TelaBoasVindas")
        const l = campo("Nome da loja")
        l.focar()
        l.texto = "Central"
        l.editado()
        keyClick(Qt.Key_Return)
        tryVerify(() => campo("Nome deste computador").entrada.activeFocus)
        editar("Nome deste computador","Nosso Caixa")
        keyClick(Qt.Key_Return)
        tryVerify(() => campo("Seu nome").entrada.activeFocus)
        editar("Seu nome","Renan")
        keyClick(Qt.Key_Return)
        tryVerify(() => campo("Senha").entrada.activeFocus)
        editar("Senha","exemplo")
        keyClick(Qt.Key_Return)
        tryVerify(() => campo("Repita a senha").entrada.activeFocus)
        compare(disco.TelaBoasVindas,{loja:"Central",caixa:"Nosso Caixa",nome:"Renan"})
        mostrar("TelaBoasVindas")
        compare(campo("Seu nome").texto,"Renan")
        compare(campo("Senha").texto,"")
        visuais("TelaBoasVindas", () => {
            arrumacao()
            const loja = campo("Nome da loja"), caixaNome = campo("Nome deste computador")
            inteiro(loja)
            verify(Tema.fino ? caixa(loja).fim <= caixa(caixaNome).y : caixa(loja).direita < caixa(caixaNome).x)
            verify(caixa(escrito("Começar")).fim < caixa(porNome("juntarEsteComputador")).y)
            verify(caixa(porNome("juntarEsteComputador")).fim <= caixa(porNome("restaurarDeOutraPasta")).y)
        })
        Api.respostas.inicio_copias = ok(Array.from({length:9},(_,i)=>({nome:"c"+i,caminho:"/c"+i,caixa:"Central",quando:(29-i)+"/12/2026 18:00"})))
        // O tema só muda em Aparência, antes de entrar nesta tela e abrir o vão.
        let lista
        visuais("RestaurarLoja", () => {
            mostrar("TelaBoasVindas")
            abrirLink("Restaurar a loja a partir da cópia")
            tryVerify(() => ServicosDaTela.janelinhasAbertas.length>0)
            const j = ServicosDaTela.janelinhasAbertas[0]
            tryCompare(j,"opened",true)
            assentar(t, 150)
            lista = procurar(j.contentItem,i=>i.rotulo==="Cópia da loja")
            verify(!!lista && lista.visible)
            compare(lista.modelo.length,9)
            verify(j.width <= w.width && j.height <= w.height)
        }, () => {
            keyClick(Qt.Key_Escape)
            tryVerify(() => !ServicosDaTela.janelinhasAbertas.length)
        })
        const senha = procurar(ServicosDaTela.janelinhasAbertas[0].contentItem, i => i.podeVer && i.entrada)
        tryVerify(() => senha.entrada.activeFocus)
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
        tryVerify(() => lista.combo.activeFocus)
        keyClick(Qt.Key_Tab)
        tryVerify(() => senha.entrada.activeFocus)
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
        tryVerify(() => lista.combo.activeFocus)
        keyClick(Qt.Key_Return)
        tryCompare(lista.janelaDeEscolha,"opened",true)
        tryVerify(() => w.activeFocusItem.objectName === "opcao_0")
        // O primeiro Enter em um cartão ainda fora da área visível apenas rola a lista.
        const grade = lista.janelaDeEscolha.contentItem
        passar(350)
        assentar(grade, 0)
        keyClick(Qt.Key_End)
        tryVerify(() => {
            const c = w.activeFocusItem
            if (c.objectName !== "opcao_8") return false
            const y = c.mapToItem(grade, 0, 0).y
            return y >= 0 && y + c.height <= grade.height
        }, 5000, "A nona cópia precisa estar inteira à vista")
        keyClick(Qt.Key_Return)
        tryCompare(t,"escolhida",8)
        tryCompare(lista.janelaDeEscolha,"opened",false)
        compare(disco.TelaBoasVindas.copia,"c8")
        tryCompare(lista.janelaDeEscolha,"visible",false)
        tryVerify(() => senha.entrada.activeFocus, 5000, "A escolha devolve o foco à senha")
        const arquivos = []
        Api.respostas.inicio_restaurar = d => {
            arquivos.push([d.arquivo,d.pasta])
            return {ok:false,erro:"Escolha outra cópia."}
        }
        t.reunirCopias([{nome:"usb",caminho:"/exemplo/usb",quando:"28/12/2026 12:00"}],"/exemplo")
        compare(lista.modelo.length,10)
        compare(t.escolhida,2)
        senha.texto = "exemplo"
        senha.focarSempre()
        tryVerify(() => senha.entrada.activeFocus)
        keyClick(Qt.Key_Return)
        tryCompare(senha,"erro","Escolha outra cópia.")
        compare(arquivos,[["/exemplo/usb","/exemplo"]])
        compare(senha.texto,"exemplo")
        lista.janelaDeEscolha.escolhida(0)
        keyClick(Qt.Key_Return)
        tryCompare(senha,"erro","Escolha outra cópia.")
        compare(arquivos[1],["/c0",""])
        compare(disco.TelaBoasVindas,{loja:"Central",caixa:"Nosso Caixa",nome:"Renan",copia:"c0"})
    }
    function test_juntar() {
        preparar()
        w.estado = {}
        const estado = {usuarios:0,chegouDado:true,pares:[{nome:"Balcão",endereco:"central",erro:""}]}
        Api.respostas.p4_identidade = ok({codigoPedido:"4F2K-9QXA-7MPC",cofreSistema:true})
        Api.respostas.p4_juntar_com_convite = ok(estado)
        Api.respostas.sync_ler = ok(estado)
        mostrar("TelaJuntar")
        tryCompare(t,"codigo","4F2K-9QXA-7MPC")
        visuais("TelaJuntar", () => {
            arrumacao()
            const c = porNome("codigoDesteCaixa"), v = porNome("conviteDaLoja")
            inteiro(c)
            verify(caixa(c).fim < caixa(v).y && caixa(v).fim < caixa(escrito("Entrar na loja")).y)
            const entrar = escrito("Entrar na loja")
            compare(entrar.width, v.width)
            verify(caixa(entrar).fim + Tema.e2 <= caixa(porNome("cartaoDoAcesso")).fim)
            if (Tema.estreito) inteiro(naTela(i => String(i.text).startsWith("Use a mesma versão")))
        })
        const convite = porNome("conviteDaLoja")
        convite.focar()
        keyClick(Qt.Key_Return)
        tryVerify(() => convite.erro.length > 0)
        convite.texto = "exemplo"
        keyClick(Qt.Key_Tab)
        const endereco = campo("Endereço do caixa da loja (só se não achar sozinho)")
        tryVerify(() => endereco.entrada.activeFocus)
        endereco.texto = "central"
        endereco.editado()
        compare(disco.TelaJuntar,{endereco:"central"})
        keyClick(Qt.Key_Return)
        tryCompare(t,"procurando", true)
        visuais("RecebendoJuntar", () => {
            arrumacao()
            inteiro(escrito("Balcão (central)"))
            verify(!naTela(i => i.objectName === "conviteDaLoja"))
        })
        keyClick(Qt.Key_Escape)
        tryVerify(() => ServicosDaTela.janelinhasAbertas.length===1)
        verify(!Api.chamados.some(x=>x.cmd==="sync_desistir_juntar"))
    }
    function test_juntar_sem_dados() {
        preparar()
        w.estado = {}
        Api.respostas.inicio_copias = ok([])
        Api.respostas.p4_identidade = {ok:false,erro:"Tente preparar o código novamente."}
        Api.respostas.sync_ler = ok({chegouDado:false, usuarios:0, pares:[]})
        Api.respostas.sync_desistir_juntar = ok({})
        mostrar("TelaBoasVindas")
        porNome("juntarEsteComputador").forceActiveFocus()
        keyClick(Qt.Key_Return)
        tryVerify(() => String(pilha().currentItem).includes("TelaJuntar") && !pilha().busy)
        t = pilha().currentItem
        tryVerify(() => !!t.erroDoCodigo)
        Api.respostas.p4_identidade = ok({codigoPedido:"4F2K-9QXA-7MPC",cofreSistema:false})
        abrirLink("Tentar de novo")
        tryCompare(t,"codigo","4F2K-9QXA-7MPC")
        const convite = porNome("conviteDaLoja")
        convite.texto="exemplo"
        Api.respostas.p4_juntar_com_convite = {ok:false, campo:"convite", erro:"Peça um novo convite."}
        convite.focarSempre()
        keyClick(Qt.Key_Return)
        tryCompare(convite,"erro","Peça um novo convite.")
        compare(convite.texto,"exemplo")
        verify(disco.TelaJuntar === undefined)
        keyClick(Qt.Key_Escape)
        tryVerify(() => String(pilha().currentItem).includes("TelaBoasVindas"))
        compare(Api.chamados.filter(x => x.cmd==="sync_desistir_juntar").length,1)
    }
    function test_juntar_reabertura() {
        preparar()
        w.estado = {juntando:true, loja:"Central", caixa:"Caixa 2"}
        disco.TelaJuntar = {endereco:"central"}
        Api.respostas.sync_ler = ok({chegouDado:true,usuarios:1,pares:[]})
        Api.respostas.usuarios_entrada = ok([{id:"u1",nome:"Ana"},{id:"u2",nome:"Bia"}])
        mostrar("TelaJuntar")
        verify(t.procurando && !naTela(i => i.objectName === "conviteDaLoja"))
        verify(!!naTela(i=>i.text==="Desistir de juntar este caixa"))
        tryVerify(() => String(pilha().currentItem).includes("TelaEntrar"),6000)
        compare(disco.TelaJuntar,null)
        verify(!Api.chamados.some(x => x.cmd==="p4_identidade" || x.cmd==="sync_desistir_juntar"))
    }
    function test_lote_de_duplicatas() {
        preparar()
        n.conflitos = Array.from({length:102},(_,i) => conflito(i+1,"Peça "+(i+1),
            {resolvido: i<99 ? "Resolvido" : "", podeManterEmLote:i!==100}))
        let ids = []
        Api.respostas.conflitos_manter_todos = d => { ids=d.ids; return ok([]) }
        mostrar("TelaDuplicatas")
        compare(t.loteCadastros,[100,102])
        verify(!!naTela(i => String(i.text).startsWith("Peça 102 ·")))
        abrirLink("Manter cadastros e resumos (2)")
        tryCompare(t,"conflitos",[])
        compare(ids,[100,102])
    }
    function test_duplicatas() {
        preparar()
        n.conflitos = [conflito("a","0142 · Pastilha de freio", {caixa:"Caixa 2",
            campos:[{nome:"Local na prateleira", ficou:"A-03", perdeu:"A-04"},{nome:"Estoque mínimo",ficou:"4",perdeu:"6"}]})]
        Api.respostas.codigos_situacao = ok({bloqueio:null,minhas:[],cruzadas:[],repetidos:[],
            juntadas:[],esperando:[],pessoasEsperando:[],pessoasRepetidas:[{tipo:"documento",codigo:"",
            pessoas:[{id:"a",nome:"Oficina Central",papel:"cliente",caixa:"A"},{id:"b",nome:"Auto Freios",papel:"fornecedor",caixa:"B"}]}]})
        mostrar("TelaDuplicatas")
        visuais("TelaDuplicatas", () => {
            inteiro(porNome("diferencasEntreCaixas").rotuloDoTitulo)
            const a=porNome("diferenca_0"), b=porNome("diferenca_1")
            verify(caixa(a).fim <= caixa(b).y)
            verify(caixa(b).fim <= caixa(escrito("Usar a do outro caixa")).y)
            verify(!naTela(i=>i.text==="Abrir" || i.text==="Mostrar mais diferenças"))
            if(!Tema.estreito) verify(caixa(escrito("A-03")).direita < caixa(escrito("A-04")).x)
        })
        abrirLink("Conferir uma por vez")
        compare(t.passo.grupo,"conflito")
        abrirLink("Pular")
        compare(t.passo.grupo,"pessoasRepetidas")
        visuais("CadastrosDuplicados", () => {
            const a=porNome("cadastroDuplicado_a"), b=porNome("cadastroDuplicado_b")
            verify(caixa(a).fim<=caixa(b).y && a.recebeTrave && b.recebeTrave)
            verify(!naTela(i=>i.text==="Abrir"))
        })
        Api.respostas.ufs_listar = ok({ufs:["SP"]})
        Api.respostas.pessoa_abrir = d => ok({id:d.id, codigo:"1", cliente:false, fornecedor:true, tipo:"J",
            nome:"Auto Freios", fantasia:"", documento:"", ie:"", telefone:"", celular:"", email:"", cep:"",
            logradouro:"", numero:"", complemento:"", bairro:"", municipio:"", uf:"SP", limiteCredito:"",
            diaVencimento:"", observacoes:"", ativo:true, veiculos:[], codigoAviso:"", historico:[]})
        const l = porNome("cadastroDuplicado_b")
        verify(!naTela(i=>i.text==="Dar código novo"))
        l.forceActiveFocus()
        keyClick(Qt.Key_Return)
        tryVerify(() => String(pilha().currentItem).includes("TelaPessoa"))
        compare(pilha().currentItem.pessoaId,"b")
        compare(pilha().currentItem.papel,"fornecedor")
    }
}
"""


if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    fotos = os.environ.get("RUSTINHO_FOTOS_ORG", "")
    if fotos:
        Path(fotos).mkdir(parents=True, exist_ok=True)
    sys.exit(config.bancada.rodar(raiz, CENA.replace("DIRETORIO", json.dumps(fotos)),
                                api=API, extras={"Sistema": config.SISTEMA},
                                casos=["Organizacao::" + c for c in sys.argv[2:]]))
