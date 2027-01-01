#!/usr/bin/env python3
"""Primeira nota na conferência de compra. Use RUSTINHO_FOTOS para guardar as imagens."""
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import qml_org_compras as compras

# A mesma compra de exemplo, com a janela e o vão da prova de Compras.
CENA = (compras.CENA.split("    function pessoas(")[0]
        + "    function nota(" + compras.CENA.split("    function nota(", 1)[1].split("    function comprar(")[0]) + r"""
    property var respostasDadas: []
    function iniciar(quantas, falhar) {
        comecar()
        respostasDadas = []
        Tema.oculto = false
        const f = nota("itens")
        f.fornecedoresPossiveis = [
            {id:"f1",nome:"Serra Distribuidora",cidade:"Apiaí · SP",telefone:"(15) 3000-0001",pecas:8},
            {id:"f2",nome:"SERRA DISTRIBUIDORA",cidade:"Itapeva · SP",telefone:"(15) 3000-0002",pecas:1}
        ].slice(0,quantas)
        Api.respostas.compra_abrir=ok(f)
        Api.respostas.compra_atualizar = d => {
            if (d.respostaFornecedor === undefined) return ok(f)
            compare(d.id, f.id)
            respostasDadas.push(d.respostaFornecedor)
            if (falhar) return {ok:false, erro:"A ficha ficou inativa."}
            const g = JSON.parse(JSON.stringify(f))
            g.fornecedoresPossiveis = []
            g.fornecedorId = d.respostaFornecedor || "novo"
            if (d.respostaFornecedor) {
                g.itens[1].acao = "ligar"
                g.itens[1].peca = g.itens[0].peca
                g.itens[1].achadoPor = "fornecedor"
                g.pendentes = 0
            }
            return ok(g)
        }
        ir("TelaCompra",{compraId:"k1"})
    }
    function painelFornecedor() {
        return ServicosDaTela.janelinhasAbertas.find(p => p.objectName === "perguntaFornecedor")
    }
    function pergunta() {
        tryVerify(() => !!painelFornecedor(),1500,"faltou a pergunta")
        aberto()
        const p=painelFornecedor()
        verify(p.noVao)
        compare(p.background.color.a,0)
        return p
    }
    function acoes(p, t) {
        return todos(p.contentItem, i=>i.visible && i.text===t && typeof i.clicked==="function")
    }
    function conferir(p) {
        const textos=todos(p.contentItem,i=>i.visible && typeof i.text==="string").map(i=>i.text).join(" ")
        for (const esperado of ["Serra Distribuidora","SERRA DISTRIBUIDORA","Apiaí","Itapeva","3000-0001","3000-0002","8 peças","1 peça"])
            verify(textos.includes(esperado),esperado)
        for (const i of todos(p.contentItem, i => i.visible && typeof i.text==="string" &&
                 (i.text.includes("Serra") || i.text.includes("mesmo fornecedor") ||
                  i.text.includes("código") || i.text.includes("sem escolher")))) {
            verify(Qt.colorEqual(i.color,"white"),"texto escuro no vão: " + i.text)
            dentro(i)
        }
        compare(acoes(p,"É este").length,2)
        compare(acoes(p,"É outro").length,1)
        for (const b of acoes(p,"É este").concat(acoes(p,"É outro"))) dentro(b)
        const seta = todos(p.background,i=>i.visible && typeof i.clicked==="function" && i.tamanho!==undefined)[0]
        dentro(seta)
        return seta
    }
    function test_voltar_e_reabrir() {
        iniciar(2)
        conferir(pergunta())
        keyClick(Qt.Key_Escape)
        fechado()
        compare(respostasDadas.length,0)
        verify(!!botao("Conferir fornecedor"))
        keyClick(Qt.Key_Tab,Qt.ControlModifier)
        tryCompare(tela,"parte","nota")
        const obs=todos(tela,i=>i.corretor==="compra_lancar" && i.texto!==undefined)[0]
        obs.texto="Não perder"
        mouseClick(botao("Conferir fornecedor"))
        mouseClick(conferir(pergunta()))
        fechado()
        compare(respostasDadas.length,0)
        mouseClick(botao("Conferir fornecedor"))
        const p = pergunta()
        mouseClick(acoes(p,"É este")[1])
        tryVerify(()=>!painelFornecedor())
        compare(respostasDadas,["f2"])
        compare(tela.compra.fornecedorId,"f2")
        compare(tela.compra.itens[1].achadoPor,"fornecedor")
        compare(obs.texto,"Não perder")
        verify(!botao("Conferir fornecedor"))
    }
    function test_outro() {
        iniciar(1)
        const p=pergunta()
        compare(acoes(p,"É este").length,1)
        mouseClick(acoes(p,"É outro")[0])
        tryVerify(()=>!painelFornecedor())
        compare(respostasDadas,[""])
        compare(tela.compra.fornecedorId,"novo")
        verify(!botao("Conferir fornecedor"))
    }
    function test_recusa() {
        iniciar(1,true)
        mouseClick(acoes(pergunta(),"É este")[0])
        tryVerify(()=>frases().includes("A ficha ficou inativa."))
        compare(tela.compra.pendentes,1)
        verify(!!painelFornecedor())
        keyClick(Qt.Key_Escape)
        tryVerify(()=>!painelFornecedor())
        verify(!!botao("Conferir fornecedor"))
    }
    function test_sem_candidata() {
        iniciar(0)
        verify(!painelFornecedor() && !botao("Conferir fornecedor"))
    }
    // Com RUSTINHO_FICHAS_COMPRAS, usa a saída das provas compras16_ do núcleo.
    readonly property var fichasCompras: (FICHAS_COMPRAS)
    function abrirCompra(caso) {
        comecar()
        Tema.oculto = false
        const f = fichasCompras[caso] || nota(caso === "lancada" ? "lancada" : "pronta")
        if (!fichasCompras[caso]) {
            if (caso === "rascunho") {
                Object.assign(f.itens[0], {conserto:true, acao:"ignorar", peca:null})
                f.ignorados = 1
            } else if (caso === "repetida" || caso === "assistente") {
                f.fornecedoresPossiveis = [{id:"f1", nome:f.fornecedor, cidade:"Itu", telefone:"", pecas:1}]
                if (caso === "repetida") {
                    Object.assign(f.itens[0], {acao:"nova", peca:null})
                    Object.assign(f.itens[1], {acao:"", peca:null, descricao:f.itens[0].descricao})
                    f.pendentes = f.novas = 1
                }
            }
        }
        const inicial = JSON.parse(JSON.stringify(f))
        if (caso === "assistente") {
            inicial.pendentes = 1
            Object.assign(inicial.itens[1], {acao:"", peca:null})
        }
        Api.respostas.compra_abrir = ok(inicial)
        ir("TelaCompra", {compraId:f.id})
        if (f.fornecedoresPossiveis?.length) {
            pergunta()
            keyClick(Qt.Key_Escape)
            fechado()
        }
        Api.respostas.compra_abrir = ok(f)
        return lista("itensDaCompra")
    }
    function test_dev3_rascunho() {
        const l = abrirCompra("rascunho")
        tela.abrirItem(0)
        compare(tela.entrada(-1,{}).itens[0].acao, "ignorar")
        compare(l.currentItem.botoesDecisao.length, 0)
        tryVerify(() => todos(l, i => i.visible && i.text === "Fica na nota, fora do estoque e do valor da compra.").length === 1)
    }
    function test_dev3_lancada() {
        const l = abrirCompra("lancada")
        tela.abrirItem(0)
        verify(!!l.currentItem.peca)
        verify(!l.currentItem.ignorado)
        verify(!l.currentItem.nomeDaLinha.includes("Conserto"))
        verify(!todos(l,i => i.visible && String(i.text).includes("fora do estoque e do valor")).length)
    }
    function test_descricao_repetida() {
        const l = abrirCompra("repetida")
        compare(tela.itemAberto, 1)
        compare(l.currentItem.item.codigoFornecedor, tela.compra.itens[1].codigoFornecedor)
        verify(l.currentItem.pendente)
        for (const estilo of ["dely","cerejeira","dely_noite","cerejeira_noite"]) {
            for (const [largura,altura] of [[1366,768],[1024,768],[800,600],[1920,1080]]) {
                ajustar([estilo,largura,altura])
                for (const t of ["Escolher peça","Cadastrar nova","Não lançar"]) {
                    const b = todos(l.currentItem, i => i.visible && i.text === t && typeof i.clicked === "function")[0]
                    dentro(b)
                    const y = b.mapToItem(l,0,0).y
                    verify(y >= -1 && y + b.height <= l.height + 1, t + " fora da lista em " + largura + "×" + altura)
                }
                if (altura === 768)
                    foto("itens_"+estilo+"_"+largura+"x768")
            }
        }
        ajustar(["dely",1366,768])
    }
    function test_assistente_sem_responder_fornecedor() {
        const l = abrirCompra("assistente")
        compare(tela.compra.pendentes, 1)
        tela.carregar()
        verify(!!botao("Conferir fornecedor"))
        compare(tela.compra.pendentes, 0)
        tela.abrirItem(1)
        verify(!!l.currentItem.peca)
        compare(tela.entrada(-1,{}).itens[1].produtoId,l.currentItem.peca.id)
        verify(!botao("Conferir pendências (1)"))
    }
    function test_fotos() {
        iniciar(2)
        const p=pergunta()
        for (const estilo of ["dely","cerejeira","dely_noite","cerejeira_noite"]) {
            for (const [l,a] of [[1366,768],[1024,600],[400,800]]) {
                ajustar([estilo,l,a])
                parado()
                conferir(p)
                foto("pergunta_"+estilo+"_"+l+"x"+a)
            }
        }
        keyClick(Qt.Key_Escape)
        fechado()
        ajustar(["dely",1366,768])
    }
}
"""
if __name__ == "__main__":
    pasta = os.environ.get("RUSTINHO_FICHAS_COMPRAS")
    fichas = {nome: json.loads((Path(pasta) / (nome + ".json")).read_text(encoding="utf-8"))
              for nome in ("rascunho", "lancada", "repetida", "assistente")} if pasta else {}
    compras.CENA = CENA.replace("(FICHAS_COMPRAS)", "(" + json.dumps(fichas, ensure_ascii=False) + ")")
    sys.exit(compras.main())
