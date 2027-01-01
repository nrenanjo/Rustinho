#!/usr/bin/env python3
"""016 T120 C. Movimento, agrupamento e preferência de Peças no Qt, sem banco."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import qml_t120_destinos as destinos  # noqa: E402

BASE, MARCO, _ = destinos.CENA.partition("    function test_rotas_data()")
API = destinos.bancada.API.replace("function consultar() {}", """
    property var fila: []
    function consultar(canal, comando, dados, depois) {
        if (comando === "produtos_buscar")
            depois(chamar(comando, dados))
        else if (comando === "laya_buscar")
            fila.push({canal, dados, depois})
    }
""")
assert MARCO and API != destinos.bancada.API
CENA = BASE.replace('name: "DestinosT120"', 'name: "PecasT120"') + r"""
    property var guardadas
    property string computador
    property var linhas
    property var ultima
    function chave() { return estado.usuario.id + "/" + computador }
    function preparar() {
        guardadas = {}
        computador = "A"
        linhas = []
        Api.respostas.menu = ok({todos:[]})
        Api.respostas.lembranca_ler = p =>
            Api.lerLembranca(p, estado, p.tela === "TelaPecas" ? guardadas[chave()] || null : null)
        Api.respostas.lembranca_guardar = p => {
            const r = Api.guardarLembranca(p, estado)
            if (r.ok && p.tela === "TelaPecas") {
                compare(p.de, estado.usuario.id)
                guardadas[chave()] = JSON.parse(JSON.stringify(p.estado))
            }
            return r
        }
        Api.respostas.produtos_buscar = p => {
            if (p.contadores) return ok({precoManual:4, noMinimo:2, semEstoque:3, versao:1})
            ultima = p
            return ok({itens:linhas, total:linhas.length, totalFiltrado:linhas.length, lidas:linhas.length, temMais:false})
        }
    }
    function botao(t, prefixo) {
        const b = achar(t, i => !!i.clicked && typeof i.text === "string" && i.text.startsWith(prefixo))
        verify(!!b, "faltou a pílula " + prefixo)
        return b
    }
    function posicao(b) { return b.mapToItem(teste,b.width/2,b.height/2) }
    function antes(a,b) {
        const p = posicao(a), q = posicao(b)
        return p.y + 2 < q.y || Math.abs(p.y - q.y) < 2 && p.x < q.x
    }
    function test_arrasto_data() {
        return ["dely","dely_noite","cerejeira","cerejeira_noite"].map((tema,i) =>
            ({tag:tema, tema, reduzido:i % 2 === 1}))
    }
    function test_arrasto(d) {
        Tema.tema = d.tema
        Tema.modoMovimento = d.reduzido ? "ligado" : "desligado"
        const f = createTemporaryObject(componente("FiltrosPecas"), teste, {x:10, y:10, width:365})
        verify(!!f)
        assentar(f, 40)
        const origem = botao(f,"○ Sem estoque"), destino = botao(f,"Preço à mão")
        const a = posicao(origem), b = posicao(destino)
        verify(a.y > b.y + 10, "a prova precisa atravessar uma quebra de linha")
        mousePress(teste,a.x,a.y)
        for (let i = 1; i <= 8; ++i)
            mouseMove(teste,a.x + (b.x-a.x)*i/8,a.y + (b.y-a.y)*i/8,12,Qt.LeftButton)
        mouseRelease(teste,b.x,b.y)
        tryVerify(() => antes(botao(f,"○ Sem estoque"),botao(f,"Preço à mão")), 1500, "não mudou de linha")
        verify(!f.ligados, "arrastar não pode ligar o filtro")
        tryVerify(() => botao(f,"○ Sem estoque").activeFocus)
        mouseClick(botao(f,"○ Sem estoque"))
        verify(f.sem && !f.manual)
        mouseClick(botao(f,"Ordem padrão"))
        tryVerify(() => antes(botao(f,"↓ No mínimo"),botao(f,"○ Sem estoque")))
        verify(f.sem, "repor a ordem não pode trocar as escolhas")
    }
    function test_teclado_e_lembranca() {
        preparar()
        let t = mostrar("TelaPecas")
        const f = findChild(t, "filtrosPecas")
        botao(f,"Mostrar inativas").forceActiveFocus()
        keyClick(Qt.Key_Right)
        verify(botao(f,"Preço à mão").activeFocus)
        keyClick(Qt.Key_Right, Qt.AltModifier)
        tryVerify(() => antes(botao(f,"↓ No mínimo"),botao(f,"Preço à mão")))
        tryVerify(() => botao(f,"Preço à mão").activeFocus)
        verify(!f.ligados)
        keyClick(Qt.Key_Space)
        verify(f.manual)
        keyClick(Qt.Key_Left)
        verify(botao(f,"↓ No mínimo").activeFocus)
        keyClick(Qt.Key_Space)
        verify(f.minimo && f.manual)
        keyClick(Qt.Key_Tab)
        verify(botao(f,"Modificado/incluso por último").activeFocus)
        assentar(f, 20)
        mouseClick(texto(f,"Em blocos"))
        tryVerify(() => guardadas[chave()]?.emBlocos === true)
        compare(guardadas[chave()].ordemFiltros.join(","), "inativas,minimo,manual,sem")
        pilha.clear(StackView.Immediate)
        for (const [id, pc, mesma] of [["outra","A",false],["operador","B",false],["operador","A",true]]) {
            computador = pc
            estado = {usuario:{id, nome:id, gerente:false}, geracaoBusca:"sessao-" + id}
            t = mostrar("TelaPecas")
            compare(antes(botao(t,"↓ No mínimo"),botao(t,"Preço à mão")), mesma)
            compare(ultima.organizacao.precoManual, mesma)
            compare(ultima.organizacao.noMinimo, mesma)
            compare((ultima.organizacao.grupos || []).join(","), mesma ? "minimo,manual" : "")
            pilha.clear(StackView.Immediate)
        }
    }
    function test_combinar_e_separar() {
        preparar()
        const t = mostrar("TelaPecas")
        const f = findChild(t, "filtrosPecas")
        mouseClick(botao(f,"Mostrar inativas"))
        mouseClick(botao(f,"↓ No mínimo"))
        verify(!texto(f,"Em blocos"), "inativas não forma bloco")
        mouseClick(botao(f,"○ Sem estoque"))
        tryVerify(() => !!texto(f,"Combinar") && !!texto(f,"Em blocos"))
        verify(ultima.inativas && ultima.organizacao.noMinimo && ultima.organizacao.semEstoque)
        compare((ultima.organizacao.grupos || []).length,0)
        botao(f,"○ Sem estoque").forceActiveFocus()
        keyClick(Qt.Key_Left, Qt.AltModifier)
        tryVerify(() => antes(botao(f,"○ Sem estoque"),botao(f,"↓ No mínimo")))
        compare((ultima.organizacao.grupos || []).length,0)
        verify(ultima.organizacao.noMinimo && ultima.organizacao.semEstoque)
        mouseClick(texto(f,"Em blocos"))
        tryVerify(() => ultima.organizacao.grupos?.join(",") === "sem,minimo")
        mouseClick(botao(f,"Preço à mão"))
        compare(ultima.organizacao.grupos.join(","),"manual,sem,minimo")
        mouseClick(botao(f,"A-Z"))
        compare(ultima.organizacao.ordem,"dia")
        compare(ultima.organizacao.grupos.join(","),"manual,sem,minimo")
        mouseClick(texto(f,"Combinar"))
        compare((ultima.organizacao.grupos || []).length,0)
        verify(ultima.organizacao.precoManual && ultima.organizacao.semEstoque && ultima.organizacao.noMinimo)
    }
    function test_filtros_do_inicio_data() {
        return [{tag:"ambos", grupos:["minimo","sem"]}, {tag:"minimo", grupos:["minimo"]},
                {tag:"sem", grupos:["sem"]}]
    }
    function test_filtros_do_inicio(d) {
        preparar()
        const salvo = {manual:true, minimo:true, sem:true, inativas:true, emBlocos:true,
                       ordemFiltros:["sem","manual","minimo","inativas"], az:true, recente:false, bloco:"dia"}
        guardadas[chave()] = salvo
        const t = mostrar("TelaPecas", {filtrosIniciais:d.grupos, buscaInicial:"filtro"})
        compare(ultima.texto, "filtro")
        verify(!ultima.inativas && !ultima.organizacao.precoManual, "vieram filtros da visita anterior")
        compare(ultima.organizacao.noMinimo,d.grupos.includes("minimo"))
        compare(ultima.organizacao.semEstoque,d.grupos.includes("sem"))
        compare((ultima.organizacao.grupos || []).length,0)
        compare(ultima.organizacao.ordem,"az")
        pilha.clear(StackView.Immediate)
        assentar(teste,20)
        verify(!Api.chamados.some(c => c.cmd === "lembranca_guardar" && c.dados.tela === "TelaPecas"))
        compare(guardadas[chave()],salvo)
    }
    function test_laya_dentro_de_cada_bloco() {
        preparar()
        function p(id, grupo) {
            return {id, grupo, nome:"Peça " + id, ativo:true, servico:false, precoManual:grupo === "manual",
                    estoqueValor:0, estoqueBaixo:true, estoque:"0", preco:"1,00", unidade:"UN",
                    bloco:grupo === "manual" ? "Preço à mão" : "Sem estoque"}
        }
        guardadas[chave()] = {manual:true, sem:true, emBlocos:true}
        linhas = [p("a","manual"),p("b","manual"),p("c","sem"),p("d","sem")]
        const t = mostrar("TelaPecas", {buscaInicial:"peça"})
        const lista = findChild(t,"listaDePecas")
        const ids = () => Array.from({length:lista.count},(_,i) => lista.model.get(i).id)
        compare(ids().join(","),"a,b,c,d")
        tryVerify(() => Api.fila.length > 0)
        const nova = p("e","manual")
        delete nova.grupo
        delete nova.bloco
        Api.fila[0].depois(ok({ordem:["d","b","d","a","c"],
            parecidas:[p("b","manual"), nova, nova, {id:"incerta",nome:"Sem estoque informado"}]}))
        compare(ids().join(","),"b,a,e,d,c")
        compare(t.encontradas,5)
        compare(lista.model.get(2).bloco,"Preço à mão")
        compare(lista.model.get(2).grupo,"manual")
        compare(lista.model.get(3).grupo,"sem")
        verify(lista.model.get(2).sugeridaPeloLaya)
    }
    function test_tab_com_filtros_desabilitados() {
        preparar()
        guardadas[chave()] = {ordemFiltros:["sem","inativas","manual","minimo"]}
        const consultar = Api.respostas.produtos_buscar
        Api.respostas.produtos_buscar = p => p.contadores
            ? ok({precoManual:0, noMinimo:2, semEstoque:0, versao:1}) : consultar(p)
        const t = mostrar("TelaPecas")
        const f = findChild(t,"filtrosPecas")
        const zero = botao(f,"○ Sem estoque"), primeira = botao(f,"Mostrar inativas")
        const manual = botao(f,"Preço à mão"), ultima = botao(f,"↓ No mínimo")
        verify(antes(zero,primeira) && antes(primeira,manual) && antes(manual,ultima))
        verify(!zero.enabled && !manual.enabled && primeira.enabled && ultima.enabled)
        t.focarBusca()
        keyClick(Qt.Key_Tab)
        verify(primeira.activeFocus,"Tab deve parar no primeiro filtro disponível")
        keyClick(Qt.Key_Right)
        verify(ultima.activeFocus, "a seta deve pular Preço à mão")
        keyClick(Qt.Key_Left)
        verify(primeira.activeFocus)
        keyClick(Qt.Key_Tab)
        verify(botao(f,"Modificado/incluso por último").activeFocus)
        verify(!f.ligados)
    }
    function test_laya_az_sinal_de_multiplicacao() {
        preparar()
        guardadas[chave()] = {minimo:true, sem:true, emBlocos:true, az:true, recente:false}
        function p(id, nome, nomeNormalizado) {
            return {id, nome, nomeNormalizado, codigo:id, ativo:true, servico:false, precoManual:false,
                    estoqueValor:0, estoqueBaixo:true, estoque:"0", preco:"1,00", unidade:"UN"}
        }
        const grupo = {grupo:"sem", bloco:"Sem estoque"}
        linhas = [Object.assign(p("z1","Zeta × Alfa","zeta alfa"),grupo),
                  Object.assign(p("z2","Zeta B","zeta b"),grupo)]
        const t = mostrar("TelaPecas", {buscaInicial:"zeta"})
        const lista = findChild(t,"listaDePecas")
        compare(lista.count,2)
        tryVerify(() => Api.fila.length > 0)
        Api.fila[0].depois(ok({ordem:["z3","z2","z1"], parecidas:[p("z3","Zeta Az","zeta az")]}))
        compare(lista.count,3)
        compare(Array.from({length:3}, (_,i) => lista.model.get(i).nome),
                ["Zeta × Alfa","Zeta Az","Zeta B"])
        compare(lista.model.get(1).grupo,"sem")
        verify(lista.model.get(1).sugeridaPeloLaya)
    }
    function test_laya_az_apos_paginacao_data() {
        return [{tag:"blocos", separar:true, recente:false},
                {tag:"combinar", separar:false, recente:false},
                {tag:"blocos_dia", separar:true, recente:true},
                {tag:"combinar_dia", separar:false, recente:true}]
    }
    function test_laya_az_apos_paginacao(d) {
        preparar()
        guardadas[chave()] = {minimo:true, sem:true, emBlocos:d.separar, az:true, recente:d.recente}
        function p(id, nome, nomeNormalizado, saldo) {
            return {id, nome, nomeNormalizado, codigo:id, ativo:true, servico:false, precoManual:false,
                    estoqueValor:saldo, estoqueBaixo:true, estoque:String(saldo), preco:"1,00", unidade:"UN"}
        }
        function comum(id, nome, nomeNormalizado, saldo) {
            const produto = p(id, nome, nomeNormalizado, saldo)
            produto.grupo = d.separar ? (saldo ? "minimo" : "sem") : ""
            const rotulo = d.separar ? (saldo ? "No mínimo" : "Sem estoque") : ""
            produto.bloco = d.recente ? (rotulo ? rotulo + " · Hoje" : "Hoje") : rotulo
            return produto
        }
        linhas = Array.from({length:100}, (_,i) => comum("p" + i, "Peça " + (100 + i), "peca " + (100 + i), 1))
        const consultar = Api.respostas.produtos_buscar
        Api.respostas.produtos_buscar = pedido => {
            if (pedido.contadores) return consultar(pedido)
            const fim = pedido.deslocamento === 100
            return ok({itens:fim ? [comum("z", "Zebra", "zebra", 0)] : linhas, total:101,
                       totalFiltrado:101, lidas:fim ? 101 : 100, temMais:!fim})
        }
        const t = mostrar("TelaPecas", {buscaInicial:"peça"})
        const lista = findChild(t,"listaDePecas")
        compare(lista.count,100)
        verify(t.temMais && t.maisUmaParte())
        tryCompare(lista,"count",101)
        verify(!t.temMais)
        compare(lista.model.get(100).nome,"Zebra")
        lista.currentIndex = 100
        const zuleica = p("u","Zuleica","zuleica",0), alfa = p("a","Alfa","alfa",0)
        tryVerify(() => Api.fila.length > 0)
        Api.fila[0].depois(ok({ordem:["u","z"], parecidas:[zuleica], falta:true}))
        compare(lista.count,102)
        compare(lista.model.get(101).nome,"Zuleica")
        tryVerify(() => Api.fila.length > 1)
        Api.fila[1].depois(ok({ordem:["u","z","a"], parecidas:[zuleica,alfa]}))
        compare(lista.count,103)
        compare(t.encontradas,103)
        const i = d.recente ? 101 : d.separar ? 100 : 0
        compare(lista.model.get(i).nome,"Alfa")
        verify(lista.model.get(i).sugeridaPeloLaya)
        compare(lista.model.get(i).grupo,d.separar ? "sem" : "")
        compare(lista.model.get(102).nome,"Zuleica")
        compare(lista.model.get(lista.currentIndex).nome,"Zebra","a seleção acompanha a peça")
        if (d.separar)
            compare(lista.model.get(99).grupo,"minimo")
        if (d.recente) {
            compare(lista.model.get(100).nome,"Zebra","preservar a seção por dia")
            compare(lista.model.get(101).bloco, d.separar ? "Sem estoque · Parecidas" : "Parecidas")
            compare(lista.model.get(102).bloco,lista.model.get(101).bloco)
        } else {
            compare(lista.model.get(101).nome,"Zebra")
        }
    }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    raise SystemExit(destinos.bancada.rodar(raiz, CENA, api=API, casos=sys.argv[2:]))
