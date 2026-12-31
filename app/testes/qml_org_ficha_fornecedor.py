#!/usr/bin/env python3
"""Código nos fornecedores na ficha real. As fotos usam só as fichas inventadas aqui."""
from pathlib import Path
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import qml_org_ficha as ficha

CENA = ficha.CENA.split("    function test_paineis_data")[0] + r"""
    function montar() {
        preparar()
        tamanho(1366, 768)
        Api.respostas.produtos_buscar = ok({itens:[], total:0, lidas:0, continuar:"", temMais:false})
        Api.respostas.pessoas_buscar = d => {
            const itens = ["Curitiba", "Londrina"].map((cidade, i) =>
                ({id:"f"+i, nome:"Serra", codigo:"031"+i, documento:"", cidade:cidade, ativo:true, fornecedor:true}))
            return ok({itens:"serra".startsWith(d.texto.toLowerCase()) ? itens : []})
        }
        Api.respostas.produto_abrir.dados.fornecedores.forEach((f,i)=>f.versao="v"+i)
        Api.respostas.produto_salvar = d => ok(Object.assign({}, Api.respostas.produto_abrir.dados, {
            nome:d.nome, fornecedores:d.codigosFornecedor.filter(c=>c.codigo && !c.retirar).map(c=>({
                fornecedorId:c.fornecedorId || "novo", fornecedor:c.fornecedor, codigo:c.codigo, fator:"1"}))
        }))
    }
    function linhas() {
        return todos(lista("cartaoPeca"), i => i.visible && i.objectName === "linhaFornecedor")
             .sort((a,b) => a.index - b.index)
    }
    function mais() {
        const b = lista("adicionarFornecedor")
        verify(!!b && b.visible && b.text === "+", "Falta o + no cartão Peça")
        return b
    }
    function escrever(c, texto) {
        c.texto = texto
        c.editado()
    }
    function enviosDaFicha(cmd) { return Api.chamados.filter(c => c.cmd === cmd) }
    function test_teclado_leitor_e_cadastro_seguinte() {
        montar()
        ir("TelaPeca")
        quieta()
        compare(linhas().length, 1)
        verify(!tela.alterado)
        digitar("cubo")
        const a = linhas()[0]
        tabAte(a.campoNome.entrada)
        digitar("serra")
        tryVerify(()=>enviosDaFicha("pessoas_buscar").length > 0)
        const d = enviosDaFicha("pessoas_buscar").pop().dados
        compare(d.papel,"fornecedor")
        compare(d.inativos,false)
        tryVerify(()=>todos(tela,i=>i.visible && typeof i.text==="string" && i.text.includes("Londrina")).length>0)
        compare(tela.coletar().codigosFornecedor[0].fornecedorId,"")
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Up)
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Return)
        compare(tela.coletar().codigosFornecedor[0].fornecedorId,"f1")
        compare(a.campoNome.texto,"Serra")
        tabAte(a.campoCodigo.entrada)
        digitar("0001234567")
        keyClick(Qt.Key_Return)
        keyClick(Qt.Key_Enter)
        compare(enviosDaFicha("produto_salvar").length,0)
        tabAte(mais())
        keyClick(Qt.Key_Return)
        tryCompare(linhas()[1].campoNome.entrada,"activeFocus",true)
        digitar("norte")
        tryVerify(()=>todos(tela,i=>i.visible && typeof i.text==="string" && i.text.includes("cadastrado junto")).length>0)
        keyClick(Qt.Key_Tab)
        verify(linhas()[1].campoCodigo.entrada.activeFocus)
        digitar("408")
        keyClick(Qt.Key_F2)
        tryCompare(tela,"salvouAqui",true)
        compare(enviosDaFicha("produto_salvar").length,1)
        compare(enviosDaFicha("produto_salvar")[0].dados.codigosFornecedor[0].codigo,"0001234567")
        compare(linhas().length,2)
        verify(linhas().every(l=>!l.campoNome.visible))
        wait(1100)
        const anterior = tela
        botao("Nova peça").click()
        tryVerify(()=>pilha().currentItem !== anterior && !pilha().busy)
        tela = pilha().currentItem
        quieta()
        compare(linhas().length,1)
        compare(linhas()[0].campoNome.texto,"")
        compare(linhas()[0].campoCodigo.texto,"")
        verify(!tela.alterado)
        const codigo = enviosDaFicha("produto_salvar")[0].dados.codigosFornecedor[0].codigo
        const item = Object.assign(resumo("p1","Cubo traseiro"), {codigoFornecedor:codigo, fornecedorNome:"Serra"})
        Api.respostas.produtos_buscar = ok({itens:[item], total:1, lidas:1, continuar:"", temMais:false})
        ir("TelaPecas",{buscaInicial:codigo})
        tryVerify(()=>todos(tela,i=>i.visible && i.codigoFornecedorExibido===codigo).length>0)
    }
    function test_lugar_remover_erro_e_servico() {
        montar()
        ir("TelaPeca",{produtoId:"p1"})
        quieta()
        compare(linhas().length,2)
        verify(linhas().every(l=>!l.campoNome.visible && l.campoCodigo.enabled))
        verify(todos(linhas()[1],i=>i.visible && typeof i.text==="string" && i.text.includes("Auto Sul") && i.text.includes("caixa com 12")).length===1)
        compare(todos(lista("cartaoPeca"),i=>i.visible && i.icone==="lixeira").length,2)
        mais().click()
        escrever(linhas()[2].campoNome,"Serra")
        const curitiba = () => todos(linhas()[2],i=>i.visible && i.nomeDaLinha && i.nomeDaLinha.includes("Curitiba"))[0]
        tryVerify(()=>!!curitiba())
        tryVerify(()=>enviosDaFicha("trabalho_guardar").length>0,4000)
        quieta()
        retratar("sugestoes",{tema:Tema.tema,l:1366,a:768})
        // O aviso de rascunho pode dividir a janela em duas. Clique onde a pessoa vê a opção.
        verify(visto(curitiba()).y < w.height)
        clicarOndeVe(curitiba())
        tryCompare(linhas()[2],"escolhido","f0")
        compare(tela.coletar().codigosFornecedor[2].fornecedorId,"f0")
        escrever(linhas()[2].campoNome,"Nova")
        compare(tela.coletar().codigosFornecedor[2].fornecedorId,"")
        mais().click()
        escrever(linhas()[3].campoCodigo,"XX")
        const tirar = todos(linhas()[2],i=>i.visible && i.icone==="lixeira")[0]
        tirar.click()
        compare(linhas().length,3)
        compare(linhas()[2].campoCodigo.texto,"XX")
        botao("Histórico").click()
        tryCompare(tela,"vista","estoque")
        compare(linhas().length,0)
        verify(!lista("adicionarFornecedor").visible)
        Api.respostas.produto_salvar = {ok:false, campo:"codigosFornecedor.2.nome", erro:"Digite o nome."}
        keyClick(Qt.Key_F2)
        tryCompare(tela,"vista","principal")
        tryCompare(linhas()[2].campoNome.entrada,"activeFocus",true)
        compare(linhas()[2].campoNome.erro,"Digite o nome.")
        escrever(linhas()[2].campoNome,"Norte")
        escrever(linhas()[2].campoCodigo,"")
        Api.respostas.produto_salvar = {ok:false, campo:"codigosFornecedor.2", erro:"Confira o código."}
        keyClick(Qt.Key_F2)
        tryCompare(linhas()[2].campoCodigo,"erro","Confira o código.")
        tryCompare(linhas()[2].campoCodigo.entrada,"activeFocus",true)
        ir("TelaPeca",{novoServico:true})
        quieta()
        compare(linhas().length,0)
        verify(!lista("adicionarFornecedor").visible)
    }
    function test_f11_e_retomada_da_nova() {
        montar()
        ir("TelaPeca")
        quieta()
        compare(linhas().length,1)
        todos(linhas()[0],i=>i.visible && i.icone==="lixeira")[0].click()
        compare(linhas().length,0)
        verify(!tela.alterado)
        mais().click()
        const a=linhas()[0]
        tryCompare(a.campoNome.entrada,"activeFocus",true)
        escrever(a.campoCodigo,"0".repeat(61))
        compare(tela.coletar().codigosFornecedor[0].codigo.length,61)
        escrever(a.campoNome,"Norte")
        a.campoCodigo.focarSempre()
        digitar("003")
        keyClick(Qt.Key_F11)
        tryVerify(()=>pilha().currentItem.objectName==="telaPecas" && !pilha().busy)
        const rec=JSON.parse(JSON.stringify(enviosDaFicha("trabalho_guardar").pop().dados))
        compare(rec.estado.ficha.codigosFornecedor[0].codigo,"003")
        keyClick(Qt.Key_Escape)
        tryVerify(()=>pilha().currentItem===tela && !pilha().busy)
        tryCompare(a.campoCodigo.entrada,"activeFocus",true)
        compare(a.campoCodigo.texto,"003")
        ir("TelaPeca",{rascunhoRecuperado:{estado:rec.estado,resumo:{id:"t1"}}})
        quieta()
        compare(linhas()[0].campoCodigo.texto,"003")
        compare(linhas()[0].campoNome.texto,"Norte")
        verify(tela.alterado)
    }
    function test_rascunho_saida_vista_e_conflito() {
        montar()
        const f = Api.respostas.produto_abrir.dados
        f.fornecedores[1].fornecedorId = "f1"
        f.fornecedores[1].fornecedor = "Serra Distribuidora"
        ir("TelaPeca",{produtoId:"p1"})
        quieta()
        compare(linhas().length,2)
        escrever(linhas()[1].campoCodigo,"MEU")
        mais().click()
        escrever(linhas()[2].campoNome,"Norte")
        escrever(linhas()[2].campoCodigo,"001")
        botao("Outros preços").click()
        tryCompare(tela,"vista","precos")
        tryVerify(()=>enviosDaFicha("trabalho_guardar").length>0,4000)
        const estado = JSON.parse(JSON.stringify(enviosDaFicha("trabalho_guardar").pop().dados.estado))
        keyClick(Qt.Key_Escape)
        tryCompare(tela,"vista","principal")
        keyClick(Qt.Key_Escape)
        const j = abriuNoVao()
        verify(j.titulo.includes("Descartar"))
        keyClick(Qt.Key_Escape)
        fecharam()
        const rec = {resumo:{id:"t1"},estado:estado}
        ir("TelaPeca",{produtoId:"p1",rascunhoRecuperado:rec})
        quieta()
        compare(tela.vista,"precos")
        keyClick(Qt.Key_Escape)
        tryCompare(tela,"vista","principal")
        compare(linhas().map(l=>l.campoCodigo.texto).join(","),"FR-0142,MEU,001")
        compare(linhas()[2].campoNome.texto,"Norte")
        f.fornecedores[1].codigo = "OUTRO"
        ir("TelaPeca",{produtoId:"p1",rascunhoRecuperado:rec})
        const escolha = abriuNoVao()
        const c = escolha.conflitos.find(c=>c.chave==="codigosFornecedor")
        verify(c.agora.includes("OUTRO") && c.anotado.includes("Norte") && c.anotado.includes("MEU"))
        for (const conflito of escolha.conflitos) escolha.marcar(conflito.chave,"anotado")
        findChild(escolha.contentItem,"escolhaDoRascunhoContinuar").click()
        fecharam()
        tela.mudarVista("principal")
        quieta()
        compare(linhas().map(l=>l.campoCodigo.texto).join(","),"FR-0142,MEU,001")
        compare(tela.coletar().codigosFornecedor[1].antes,"OUTRO")
    }
    function lixeira(l) {
        const b = todos(l,i=>i.visible && i.icone==="lixeira")[0]
        verify(!!b,"A linha precisa de uma lixeira")
        return b
    }
    function desfazer(l) {
        const b = todos(l,i=>i.visible && i.text==="Desfazer" && i.clicked!==undefined)[0]
        verify(!!b,"A retirada pode ser desfeita")
        return b
    }
    function test_retirar_desfazer_e_sair_sem_salvar() {
        montar()
        ir("TelaPeca",{produtoId:"p1"})
        quieta()
        const a=linhas()[0]
        tabAte(lixeira(a))
        keyClick(Qt.Key_Return)
        verify(tela.alterado)
        compare(tela.coletar().codigosFornecedor[0].retirar,true)
        verify(a.campoCodigo.somenteLeitura)
        desfazer(a).click()
        verify(!tela.alterado && !a.campoCodigo.somenteLeitura)
        escrever(a.campoCodigo,"ANOTADO")
        lixeira(a).click()
        desfazer(a).click()
        compare(a.campoCodigo.texto,"ANOTADO")
        lixeira(a).click()
        keyClick(Qt.Key_Escape)
        const j=abriuNoVao()
        verify(j.titulo.includes("Descartar"))
        botaoCom(j.contentItem,"Descartar").click()
        fecharam()
        compare(enviosDaFicha("produto_salvar").length,0)
        ir("TelaPeca",{produtoId:"p1"})
        quieta()
        compare(linhas()[0].campoCodigo.texto,"FR-0142")
        verify(!tela.alterado)
    }
    function test_retirar_retomar_recusa_e_salvar() {
        montar()
        ir("TelaPeca",{produtoId:"p1"})
        quieta()
        lixeira(linhas()[1]).click()
        tryVerify(()=>enviosDaFicha("trabalho_guardar").length>0,4000)
        const estado=JSON.parse(JSON.stringify(enviosDaFicha("trabalho_guardar").pop().dados.estado))
        compare(estado.ficha.codigosFornecedor[1].retirar,true)
        compare(estado.ficha.codigosFornecedor[1].versao,"v1")
        compare(enviosDaFicha("produto_salvar").length,0)
        ir("TelaPeca",{produtoId:"p1",rascunhoRecuperado:{estado:estado,resumo:{id:"t1"}}})
        quieta()
        verify(tela.alterado)
        desfazer(linhas()[1])
        const salvar=Api.respostas.produto_salvar
        Api.respostas.produto_salvar={ok:false,campo:"codigosFornecedor.1",erro:"Dois caixas ligaram este código."}
        keyClick(Qt.Key_F2)
        tryCompare(linhas()[1].campoCodigo,"erro","Dois caixas ligaram este código.")
        tryCompare(linhas()[1].campoCodigo.entrada,"activeFocus",true)
        desfazer(linhas()[1]).click()
        verify(!tela.alterado)
        compare(linhas()[1].campoCodigo.erro,"")
        Api.respostas.produto_salvar=salvar
        lixeira(linhas()[1]).click()
        keyClick(Qt.Key_F2)
        tryCompare(tela,"salvouAqui",true)
        const enviado=enviosDaFicha("produto_salvar").pop().dados.codigosFornecedor
        compare(enviado[1].antes,"P-60")
        compare(enviado[1].retirar,true)
        compare(enviado[1].fornecedorId,"f2")
        compare(linhas().length,1)
        compare(linhas()[0].campoCodigo.texto,"FR-0142")
        compare(tela.alterado,false)
        Api.respostas.produtos_buscar=ok({itens:[resumo("p1","Cubo")], total:1, lidas:1, continuar:"", temMais:false})
        ir("TelaPecas",{buscaInicial:"Cubo"})
        tryVerify(()=>todos(tela,i=>i.visible && i.codigoFornecedorExibido==="—").length>0)
    }
    function test_retirar_nunca_transfere_para_o_codigo_do_outro_caixa() {
        montar()
        ir("TelaPeca",{produtoId:"p1"})
        quieta()
        lixeira(linhas()[1]).click()
        const estado=JSON.parse(JSON.stringify(tela.coletarRetrato()))
        const f=Api.respostas.produto_abrir.dados.fornecedores[1]
        f.codigo="NOVO"
        f.versao="outro"
        ir("TelaPeca",{produtoId:"p1",rascunhoRecuperado:{estado:estado,resumo:{id:"t1"}}})
        const j=abriuNoVao()
        const c=j.conflitos.find(c=>c.chave==="codigosFornecedor")
        verify(c.agora.includes("NOVO") && c.anotado.includes("Retirar") && c.anotado.includes("P-60"))
        for (const conflito of j.conflitos) j.marcar(conflito.chave,"anotado")
        findChild(j.contentItem,"escolhaDoRascunhoContinuar").click()
        fecharam()
        const linhasAtuais=tela.coletar().codigosFornecedor
        compare(linhasAtuais.length,2)
        compare(linhasAtuais[1].codigo,"NOVO")
        verify(!linhasAtuais[1].retirar)
    }
    function test_dimensoes_data() {
        const casos = []
        for (const tema of ["dely","dely_noite","cerejeira","cerejeira_noite"])
            for (const [l,a] of [[1366,768],[1920,1080],[1024,600],[400,800]])
                casos.push({tag:tema+l,tema:tema,l:l,a:a})
        return casos
    }
    function fotoDoCartao(nome,d) {
        // As medidas acima incluem o aviso. A foto mostra o cartão depois de dispensá-lo.
        assentar(tela,200)
        if (fila) fila.retirar("edicao")
        fechado()
        retratar(nome,d)
    }
    function test_dimensoes(d) {
        montar()
        tamanho(d.l,d.a)
        Tema.tema=d.tema
        ir("TelaPeca")
        quieta()
        for (const n of [0,1,3,12]) {
            if (n>0) {
                const f = Api.respostas.produto_abrir.dados
                f.fornecedores = Array.from({length:n},(_,i)=>({
                    fornecedorId:"f"+i, fornecedor:i===0?"Original Rodas Ltda":i===11?"W".repeat(100):"Distribuidora de Componentes para Caminhões e Ônibus de Estrada do Sul "+i,
                    codigo:"TEC1369-"+i, fator:i%2?"12":"1"}))
                tela.preencher(f)
                tela.produtoId=f.id
            }
            assentar(tela,80)
            const ls=linhas()
            compare(ls.length,n||1)
            const cartao=cartaoDaFicha("cartaoPeca")
            let anterior=cartao.y
            for (const l of ls) {
                const r=lugar(l)
                verify(r.y>=anterior-1 && r.pe<=cartao.pe+1 && r.x>=cartao.x && r.x+r.w<=cartao.x+cartao.w+1)
                anterior=r.pe
                const controles=todos(l,i=>i.visible && (i.entrada || i.icone==="lixeira" || i.objectName==="nomeFornecedorGravado" || i.objectName==="adicionarFornecedor"))
                for (const item of controles) {
                    const p=lugar(item)
                    verify(p.w>0 && p.x>=r.x-1 && p.x+p.w<=r.x+r.w+1 && p.y>=r.y-1 && p.pe<=r.pe+1)
                    for (const outro of controles) {
                        if (item===outro) continue
                        const q=lugar(outro)
                        verify(p.x>=q.x+q.w || q.x>=p.x+p.w || p.y>=q.pe || q.y>=p.pe,"controles sobrepostos")
                    }
                }
            }
            const ultima=ls[ls.length-1]
            if (n || d.l===400 || d.l===1024) ultima.campoCodigo.focarSempre()
            tryVerify(()=>lugar(ultima).pe<=w.height+1 && lugar(ultima).y>=0,4000,"A última linha deve caber inteira")
            const b=lugar(mais())
            verify(b.x+b.w<=cartao.x+cartao.w && b.pe<=w.height+1)
            if ((d.tema==="dely" || d.l===1366) && (n===0 || n===3))
                fotoDoCartao(n===0 ? "nova" : "fornecedores",d)
            if (n) {
                lixeira(ultima).click()
                const voltar=desfazer(ultima)
                assentar(tela,100)
                parado()
                tryVerify(()=>lugar(ultima).pe<=w.height-partida.vao+1 && lugar(ultima).y>=0,4000,"Retirada inteira " + JSON.stringify([d.l,n,lugar(ultima),w.height,partida.vao,ultima.comCursor,voltar.activeFocus,lugar(tela)]))
                const v=lugar(voltar)
                verify(v.x+v.w<=cartao.x+cartao.w && v.y>=lugar(ultima.campoCodigo).pe)
                if (n===3 && (d.tema==="dely" || d.l===1366)) fotoDoCartao("retirada",d)
                voltar.click()
                verify(!tela.coletar().codigosFornecedor.some(c=>c.retirar))
            }
        }
    }
}
"""

if __name__ == "__main__":
    ficha.CENA = CENA
    sys.exit(ficha.main())
