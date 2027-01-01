//! TEL-31. O build de teste usa as mesmas telas, com medições nos pontos indicados.
//! Os arquivos originais não são escritos. Essas duas telas abrem por URL.
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

pub fn preparar() -> PathBuf {
    let pasta = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let mut pontos = BTreeMap::from_iter(MEDICOES.iter().copied());
    let mut qrc = String::from("<RCC><qresource prefix=\"/qt/qml/rustinho/qml\">\n");
    for nome in ["Main.qml", "SecaoEncomendas.qml"] {
        let origem = fs::read_to_string(format!("qml/{nome}")).unwrap();
        let mut teste = String::new();
        for linha in origem.lines() {
            if let Some(chave) = linha.trim().strip_prefix("// @prova ") {
                let trecho =
                    pontos.remove(chave).unwrap_or_else(|| panic!("Ponto de teste desconhecido ou repetido: {chave}"));
                teste.push_str(&linha[..linha.len() - linha.trim_start().len()]);
                teste.push_str(trecho);
            } else {
                teste.push_str(linha);
            }
            teste.push('\n');
        }
        fs::write(pasta.join(nome), teste).unwrap();
        qrc.push_str(&format!("<file alias=\"{nome}\">{nome}</file>\n"));
    }
    assert!(pontos.is_empty(), "Faltaram pontos do diagnóstico da lista: {:?}", pontos.keys());
    let arquivo = pasta.join("lista_teste.qrc");
    fs::write(&arquivo, qrc + "</qresource></RCC>\n").unwrap();
    arquivo
}

const MEDICOES: &[(&str, &str)] = &[
    (
        "janela",
        r##"property string modoK2: ""
    property var secaoK2: null
    property int ordemK2: 0
    property string anteriorK2: ""
    // T040. Só o ensaio com desenho por software liga a leitura do quadro.
    // Não listar os textos nem contar as 2.000 linhas durante a rolagem.
    property var xmlT040: null
    function entradaT040(t, tecla) {
        const s = pilha.currentItem
        if (!s || s.objectName !== "telaPendenciasXml") return
        if (t === "aperta") {
            if (!xmlT040) {
                xmlT040 = {teclas: 0, anterior: 0, quadros: [], abriu: false, filtrou: false}
                janela.frameSwapped.connect(quadroT040)
                // xml_lote_aplicar devolve a conferência e a gravação juntas.
                s.cadastradasChanged.connect(() => {
                    if (s.cadastradas === 2000)
                        console.info("T040@" + JSON.stringify(["gravar", Date.now() - xmlT040.toque, xmlT040.toque]))
                })
            }
            xmlT040.toque = Date.now()
        }
        if (t === "tecla" && tecla === Qt.Key_PageDown && xmlT040) {
            if (++xmlT040.teclas === 1) xmlT040.anterior = Date.now()
        }
    }
    function quadroT040() {
        const s = pilha.currentItem, x = xmlT040
        if (!s || s.objectName !== "telaPendenciasXml" || s.pagina !== "novas" || s.estado !== "pronto") return
        const l = s.listaNovas
        if (!l || !l.visible || !l.noLugar) return
        const agora = Date.now()
        if (x.anterior) {
            x.quadros.push(agora - x.anterior)
            x.anterior = agora
        }
        const linha = l.currentItem
        if (!linha || !linha.visible || linha.height <= 0 || linha.y >= l.contentY + l.height
                || linha.y + linha.height <= l.contentY) return
        if (!x.abriu && linha.posicao === 0) {
            x.abriu = true
            console.info("T040@" + JSON.stringify(["abrir", agora - x.toque]))
        } else if (x.anterior && x.teclas === 80 && linha.posicao === 640) {
            x.anterior = 0
            console.info("T040@" + JSON.stringify(["rolar", x.teclas, x.quadros]))
        } else if (!x.filtrou && s.filtroFornecedor && s.ordemNovas.length === 1000 && linha.posicao === 0) {
            x.filtrou = true
            console.info("T040@" + JSON.stringify(["filtrar", agora - x.toque]))
        }
    }
    function eventoK2(t,a,b) {
        if (!modoK2) return
        if (modoK2 === "xml-t040") return entradaT040(t,a)
        const s = secaoK2
        const l = s ? s.listaK2 : null
        const p = l ? l.mapToItem(null,0,0) : null
        if (t === "captura" || t === "recebe" || t === "item") a = a === l
        console.info("K2@" + JSON.stringify({
            n: ++ordemK2, ms: Date.now(), t, a, b, modo: modoK2,
            janela: [width,height], n6: cliqueDescartado.running, descida: descidaDasTelas,
            atraso: atrasoConferenciaTeste, anterior: anteriorK2,
            geo: l ? [p.x,p.y,l.width,l.height] : null,
            y: l ? l.contentY : null, origem: l ? l.originY : null,
            d: l && l.dragging, m: l && l.moving, f: l && l.flicking,
            indice: l ? l.currentIndex : null, count: l ? l.count : null,
            escolha: s ? s.linhaEscolhida : null
        }))
        if (t === "sai") anteriorK2 = a
        if (s && ["aperta","move","solta","tecla"].includes(t)) s.entradaK2(t,a,b)
    }
    function ligarK2(s) {
        if (s === secaoK2) return
        secaoK2 = s
        s.instalarK2(modoK2, (t,a,b) => eventoK2(t,a,b))
    }
    onModoK2Changed: {
        if (modoK2 && modoK2 !== "xml-t040") {
            cliqueDescartado.runningChanged.connect(() => eventoK2("n6"))
            descidaDasTelasChanged.connect(() => eventoK2("descida"))
            activeFocusItemChanged.connect(() => {
                for (let x = activeFocusItem; x; x = x.parent)
                    if (typeof x.instalarK2 === "function") ligarK2(x)
                eventoK2("ativo",String(activeFocusItem))
            })
            eventoK2("inicio")
        }
    }"##,
    ),
    ("leitura", r##"if (modoK2) eventoK2("leitura")"##),
    ("item", r##"if (modoK2 && typeof item.instalarK2 === "function") ligarK2(item)"##),
    (
        "lista",
        r##"property alias listaK2: lista
    property var k2: null
    function instalarK2(modo,log) {
        if (k2) return
        k2 = {modo,log, b:false, inicio:null, indice:0}
        painelChanged.connect(() => log("painel"))
        linhaEscolhidaChanged.connect(() => log("escolha"))
        lista.countChanged.connect(() => log("count"))
        lista.currentIndexChanged.connect(() => log("indice"))
        lista.contentYChanged.connect(() => log("y"))
        lista.movingChanged.connect(() => log("moving"))
        lista.draggingChanged.connect(() => log("dragging"))
        lista.flickingChanged.connect(() => log("flicking"))
        log("lista")
    }
    function reterK2(tipo,fn) {
        if (!k2.b || !k2.modo.startsWith(tipo+"-") || k2.liberado) return false
        k2.fn = fn
        k2.log("retido",tipo)
        return true
    }
    function prepararK2() {
        lista.forceLayout()
        const m = k2.modo
        if (m.startsWith("HF-")) lista.contentY = lista.itemAtIndex(0).y
        if (m.startsWith("linha-")) lista.contentY = lista.itemAtIndex(1).y
        if (m.startsWith("pixel-")) lista.contentY = lista.originY+24
        if (m === "HC2") {
            lista.positionViewAtEnd()
            lista.contentY -= 36
        }
        k2.log("pronto")
    }
    function entradaK2(t,a,b) {
        const k = k2
        if (!k || !k.b) return
        if (k.modo === "B4" && t === "tecla" && (a === Qt.Key_F6 || a === Qt.Key_F7)) {
            if (a === Qt.Key_F6) lista.contentY = lista.originY+24
            else lista.positionViewAtIndex(2,ListView.Beginning)
            k.log("guardar",a)
            recarregarNoLugar()
        }
        if (k.modo === "R11" && t === "tecla") {
            if (a === Qt.Key_F8 || a === Qt.Key_F9) {
                const i = Math.floor(k.indice++ / 2)
                lista.positionViewAtIndex(i,ListView.Beginning)
                lista.forceLayout()
                const alvo = lista.itemAtIndex(i)
                linhaEscolhida = ""
                k.vizinho = alvo.nextItemInFocusChain(a === Qt.Key_F9)
                k.vizinho.forceActiveFocus()
                alvo.nomearK2()
                lista.contentY = alvo.y+20
                k.alvo = alvo
                k.log("parcial",alvo.e.id,k.vizinho.activeFocus)
            } else if (k.alvo && (a === Qt.Key_Tab || a === Qt.Key_Backtab)) {
                k.log("concorrente")
                k.alvo.forceActiveFocus(Qt.OtherFocusReason)
                k.log("automatico")
                k.vizinho.forceActiveFocus()
                linhaEscolhida = ""
                k.alvo = null
                k.log("navegar")
            }
        }
        if (!k.fn) return
        if (t === "aperta" && a === 40) k.inicio = b
        if (k.inicio === null) return
        if ((k.modo.endsWith("-fim") && t === "move" && b === k.inicio-250)
                || (k.modo.endsWith("-solto") && t === "solta")) {
            Qt.callLater(() => {
                if (!k.fn) return
                const fn = k.fn
                k.fn = null
                k.liberado = true
                k.y = lista.contentY
                k.log("entrega")
                fn()
                k.log("entregue")
            })
        }
    }"##,
    ),
    (
        "busca",
        r##"onBuscaAgendada: cursor => { if (k2) k2.log("agendaBusca", cursor) }
    onBuscaRetomada: (cursor, comFoco) => { if (k2) k2.log("executaBusca", cursor, comFoco) }"##,
    ),
    (
        "agendar",
        r##"if (k2 && k2.b) {
            if (k2.modo.startsWith("linha-")) { i = 1; deslocamento = -1 }
            if (k2.modo.startsWith("pixel-")) { i = -1; deslocamento = 24 }
            if (i >= 0 || deslocamento > 0) k2.log("agenda",i,deslocamento)
        }"##,
    ),
    (
        "repor_linha",
        r##"if (k2) k2.log("executa","linha",i)
                if (k2 && reterK2("linha",reporlinha)) return"##,
    ),
    ("antes_linha", r##"if (k2) k2.log("abre","linha",i)"##),
    ("depois_linha", r##"if (k2) k2.log("fecha","linha",i)"##),
    (
        "repor_pixel",
        r##"if (k2) k2.log("executa","pixel",deslocamento)
                if (k2 && reterK2("pixel",reporpixel)) return"##,
    ),
    ("antes_pixel", r##"if (k2) k2.log("abre","pixel",deslocamento)"##),
    ("depois_pixel", r##"if (k2) k2.log("fecha","pixel",deslocamento)"##),
    ("preparar", r##"if (k2 && k2.b && k2.modo !== "natural") Qt.callLater(prepararK2)"##),
    (
        "consulta",
        r##"if (!k2 || !reterK2("HF",() => {
                lista.highlightFollowsCurrentItem = false
                k2.trocando = true
                painel = r.dados
            }))"##,
    ),
    (
        "pedido",
        r##"if (k2 && dados.id === "k-B") {
            k2.b = true
            k2.log("B")
        }"##,
    ),
    (
        "identificacao",
        r##"function nomearK2() {
                    objectName = "alvoK2"+index
                    for (const c of acoesEnc.children)
                        if (c.text === "Cancelar encomenda") c.objectName = "cancelarK2"+index
                }"##,
    ),
    (
        "referencia",
        r##"const k = secao.k2
                    // O reset do modelo zera a rolagem por si. Isole o efeito do foco.
                    if (k && k.trocando && index === 0) {
                        k.trocando = false
                        lista.contentY = k.y
                        k.log("referencia",index,e.id)
                    }"##,
    ),
    (
        "foco",
        r##"if (secao.k2) secao.k2.log(activeFocus ? "foco" : "perde",linha.index,
                        [linha.e ? linha.e.id : "",motivoDaEncomenda])"##,
    ),
    ("antes_foco", r##"if (secao.k2) secao.k2.log("abre","HF",linha.index)"##),
    ("depois_foco", r##"if (secao.k2) secao.k2.log("fecha","HF",linha.index)"##),
];
