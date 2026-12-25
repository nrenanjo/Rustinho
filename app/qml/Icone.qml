import QtQuick
import QtQuick.Shapes
import rustinho

// Ícones simples, desenhados com linhas numa grade de 24 x 24.
Item {
    id: icone
    // Sem nome, ou com um nome que não existe, não desenha nada (024). A lupa ("busca") é só o ícone da opção "Buscar"
    // do assistente de XML; nenhuma barra de busca nem campo a mostra.
    property string nome: ""
    property color cor: Tema.tinta
    property real tamanho: 20
    property real espessura: 1.9

    implicitWidth: tamanho
    implicitHeight: tamanho

    readonly property string traco: desenhos[nome] || ""
    readonly property var cheios: ({estrela:true, estrelinhaCheia:true})
    readonly property var desenhos: ({
        "estrela": "M12 1 Q13 11 23 12 Q13 13 12 23 Q11 13 1 12 Q11 11 12 1 Z",
        "lista": "M3 5 L4 5 M3 12 L4 12 M3 19 L4 19 M8 5 H21 M8 12 H21 M8 19 H21",
        "tabela": "M3 4 H21 V20 H3 Z M3 9 H21 M3 15 H21 M9 4 V20",
        "loja": "M4 11 V21 H20 V11 M9 21 V15 H15 V21 M2 8 L5 3 H19 L22 8 Q22 14 17 10 Q14 14 12 10 Q9 14 7 10 Q2 14 2 8 Z",
        "cruzar": "M3 6 H6 Q10 6 12 12 T18 18 H21 M17 14 L21 18 L17 22 M3 18 H6 Q9 18 10 15 M14 9 Q15 6 18 6 H21 M17 2 L21 6 L17 10",
        "salvar": "M3 3 H16 L21 8 V21 H3 Z M8 3 V9 H15 V3 M7 21 V14 H17 V21",
        "desfazer": "M9 4 L3 10 L9 16 M3 10 H13 Q21 10 21 20",
        "vistoCirculo": "M21 12 A9 9 0 1 1 3 12 A9 9 0 1 1 21 12 M8 12 L11 15 L17 9",
        "sol": "M 16 12 A 4 4 0 1 1 8 12 A 4 4 0 1 1 16 12 M 12 2.5 L 12 4.5 M 12 19.5 L 12 21.5 M 2.5 12 L 4.5 12 M 19.5 12 L 21.5 12 M 5.3 5.3 L 6.7 6.7 M 17.3 17.3 L 18.7 18.7 M 5.3 18.7 L 6.7 17.3 M 17.3 6.7 L 18.7 5.3",
        "lua": "M 19.5 14.5 A 8 8 0 1 1 9.5 4.5 A 6.5 6.5 0 0 0 19.5 14.5 Z",
        "camera": "M 3.5 8 L 7.5 8 L 9 5.5 L 15 5.5 L 16.5 8 L 20.5 8 L 20.5 18.5 L 3.5 18.5 Z M 15.5 13 A 3.5 3.5 0 1 1 8.5 13 A 3.5 3.5 0 1 1 15.5 13",
        "busca": "M 17 10.5 A 6.5 6.5 0 1 1 4 10.5 A 6.5 6.5 0 1 1 17 10.5 M 15.4 15.4 L 20 20",
        "voltar": "M 19 12 L 5 12 M 11 6 L 5 12 L 11 18",
        "seguir": "M 5 12 L 19 12 M 13 6 L 19 12 L 13 18",
        "mais": "M 12 5 L 12 19 M 5 12 L 19 12",
        "fechar": "M 6.5 6.5 L 17.5 17.5 M 17.5 6.5 L 6.5 17.5",
        "lixeira": "M 4.5 7 L 19.5 7 M 9.5 7 L 9.5 4.5 L 14.5 4.5 L 14.5 7 M 6.5 7 L 7.5 19.5 L 16.5 19.5 L 17.5 7 M 10.5 10.5 L 10.5 16 M 13.5 10.5 L 13.5 16",
        "check": "M 5 12.5 L 10 17.5 L 19 7",
        // O aviso para saber: a lua crescente fina, e não mais o "i" num círculo (dono, 22/12; 024, 01 §6).
        "info": "M 15 3.9 A 8.8 8.8 0 1 0 19.8 15.2 A 7.4 7.4 0 1 1 15 3.9 Z",
        "baixo": "M 6 9.5 L 12 15.5 L 18 9.5",
        "cima": "M 6 14.5 L 12 8.5 L 18 14.5",
        "direita": "M 9.5 6 L 15.5 12 L 9.5 18",
        "pino": "M 12 15.5 L 12 21 M 7.5 3.5 L 16.5 3.5 M 9 3.5 L 9 9 L 6 13 L 6 15.5 L 18 15.5 L 18 13 L 15 9 L 15 3.5",
        "sair": "M 13.5 5 L 13.5 4 L 4.5 4 L 4.5 20 L 13.5 20 L 13.5 19 M 9.5 12 L 20.5 12 M 16.5 8 L 20.5 12 L 16.5 16",
        "caixa": "M 4 8 L 12 4 L 20 8 L 20 16 L 12 20 L 4 16 Z M 4 8 L 12 12 L 20 8 M 12 12 L 12 20",
        "pessoa": "M 16 8 A 4 4 0 1 1 8 8 A 4 4 0 1 1 16 8 M 4.5 20 C 5.5 15 18.5 15 19.5 20",
        "lapis": "M 4.5 19.5 L 5 16 L 16 5 L 19 8 L 8 19 Z M 14 7 L 17 10",
        "ajuste": "M 4 8 L 20 8 M 4 16 L 20 16 M 9 5.5 L 9 10.5 M 15 13.5 L 15 18.5",
        "relogio": "M 20 12 A 8 8 0 1 1 4 12 A 8 8 0 1 1 20 12 M 12 7.5 L 12 12 L 15 14",
        "mensagem": "M 4.5 5.5 L 19.5 5.5 L 19.5 16 L 11 16 L 7 19.5 L 7 16 L 4.5 16 Z",
        // 016 T080: o olho egípcio (sobrancelha, o traço que se estende, a íris, a lágrima e a volta), aberto e riscado.
        "olho": "M 3.5 6.8 C 8.5 4.2 15.5 4.2 20.8 6.6 M 2.8 11.6 C 6.5 7.6 13.5 7.4 17.6 10.6 L 21.6 10.6 M 4.4 12.2 C 8 14.6 13.6 14.4 17.6 10.6 M 12.8 10.9 A 2.2 2.2 0 1 1 8.4 10.9 A 2.2 2.2 0 1 1 12.8 10.9 M 9.2 14 L 8.4 20 M 13.2 14 C 14.6 16.6 15.4 19.4 17.8 19.6 C 19.4 19.7 19.8 17.8 18.4 17.3",
        "olhoRiscado": "M 3.5 6.8 C 8.5 4.2 15.5 4.2 20.8 6.6 M 2.8 11.6 C 6.5 7.6 13.5 7.4 17.6 10.6 L 21.6 10.6 M 4.4 12.2 C 8 14.6 13.6 14.4 17.6 10.6 M 12.8 10.9 A 2.2 2.2 0 1 1 8.4 10.9 A 2.2 2.2 0 1 1 12.8 10.9 M 9.2 14 L 8.4 20 M 13.2 14 C 14.6 16.6 15.4 19.4 17.8 19.6 C 19.4 19.7 19.8 17.8 18.4 17.3 M 18.5 3 L 7.5 21",
        // 016 T080: só o risco do olho oculto, na direção da imagem do dono (de cima à direita para baixo à esquerda).
        "riscoDoOlho": "M 18.5 3 L 7.5 21",
        "impressora": "M 7.5 9 L 7.5 4.5 L 16.5 4.5 L 16.5 9 M 7.5 16.5 L 4.5 16.5 L 4.5 9 L 19.5 9 L 19.5 16.5 L 16.5 16.5 M 7.5 13 L 16.5 13 L 16.5 20 L 7.5 20 Z",
        // Pílulas da tela inicial (0.9.15).
        "carrinho": "M 2.5 4.5 L 5.5 4.5 L 7.5 15 L 18 15 L 20 7.5 L 6.3 7.5 M 10.5 19 A 1.4 1.4 0 1 1 7.7 19 A 1.4 1.4 0 1 1 10.5 19 M 18 19 A 1.4 1.4 0 1 1 15.2 19 A 1.4 1.4 0 1 1 18 19",
        "engrenagem": "M 18.75 10.13 L 21.08 10.52 L 21.08 13.48 L 18.75 13.87 L 18.09 15.45 L 19.47 17.37 L 17.37 19.47 L 15.45 18.09 L 13.87 18.75 L 13.48 21.08 L 10.52 21.08 L 10.13 18.75 L 8.55 18.09 L 6.63 19.47 L 4.53 17.37 L 5.91 15.45 L 5.25 13.87 L 2.92 13.48 L 2.92 10.52 L 5.25 10.13 L 5.91 8.55 L 4.53 6.63 L 6.63 4.53 L 8.55 5.91 L 10.13 5.25 L 10.52 2.92 L 13.48 2.92 L 13.87 5.25 L 15.45 5.91 L 17.37 4.53 L 19.47 6.63 L 18.09 8.55 Z M 15 12 A 3 3 0 1 1 9 12 A 3 3 0 1 1 15 12",
        // T081: Rascunhos (a folha com o lápis por cima).
        "rascunho": "M 11 20.5 L 4.5 20.5 L 4.5 3.5 L 12.5 3.5 L 16.5 7.5 L 16.5 10 M 12.5 3.5 L 12.5 7.5 L 16.5 7.5 M 7.5 11 L 13.5 11 M 7.5 14 L 11 14 M 13 21 L 13.5 18 L 19.5 12 L 22 14.5 L 16 20.5 Z M 18 13.5 L 20.5 16",
        "documento": "M 6 3.5 L 14 3.5 L 18.5 8 L 18.5 20.5 L 6 20.5 Z M 14 3.5 L 14 8 L 18.5 8 M 9 12 L 15.5 12 M 9 15 L 15.5 15 M 9 18 L 13 18",
        "registradora": "M 4 20 L 20 20 L 20 13.5 L 4 13.5 Z M 6 13.5 L 7 8.5 L 17 8.5 L 18 13.5 M 9.5 8.5 L 9.5 4.5 L 15 4.5 L 15 8.5 M 7.5 17 L 9 17 M 11.25 17 L 12.75 17 M 15 17 L 16.5 17 M 8.5 11 L 15.5 11",
        "trocas": "M 4 8.5 L 18.5 8.5 M 14.5 4.5 L 18.5 8.5 L 14.5 12.5 M 20 15.5 L 5.5 15.5 M 9.5 11.5 L 5.5 15.5 L 9.5 19.5",
        "nota": "M 6 3.5 L 18 3.5 L 18 20.5 L 15.6 19 L 13.2 20.5 L 10.8 19 L 8.4 20.5 L 6 19 Z M 9 8 L 15 8 M 9 11.5 L 15 11.5 M 9 15 L 12.5 15",
        "clientes": "M 15 8 A 3 3 0 1 1 9 8 A 3 3 0 1 1 15 8 M 6.5 19.5 C 7 14.5 17 14.5 17.5 19.5 M 21 9.5 A 2.2 2.2 0 1 1 16.6 9.5 M 3 9.5 A 2.2 2.2 0 1 0 7.4 9.5 M 18.5 14 C 20.5 14.3 21.5 15.8 21.8 18 M 5.5 14 C 3.5 14.3 2.5 15.8 2.2 18",
        "cesta": "M 3 10 L 21 10 L 19 19.5 L 5 19.5 Z M 7.5 10 L 11 4 M 16.5 10 L 13 4 M 9 13 L 9.5 16.5 M 12 13 L 12 16.5 M 15 13 L 14.5 16.5",
        "barras": "M 4 20 L 20 20 M 6.5 20 L 6.5 13 L 9.5 13 L 9.5 20 M 10.5 20 L 10.5 8 L 13.5 8 L 13.5 20 M 14.5 20 L 14.5 4.5 L 17.5 4.5 L 17.5 20",
        "chave": "M 14.5 3.8 A 5 5 0 0 0 9.8 10.6 L 3.8 16.6 A 2.3 2.3 0 0 0 7.4 20.2 L 13.4 14.2 A 5 5 0 0 0 20.2 9.5 L 17 12.7 L 13.3 12.4 L 13 8.7 L 16.2 5.5 A 5 5 0 0 0 14.5 3.8 Z",
        "pizza": "M 11 4 A 8.5 8.5 0 1 0 20 13 L 11 13 Z M 13.5 2.5 A 8.5 8.5 0 0 1 21.5 10.5 L 13.5 10.5 Z",
        // Configurações › Simultaneidade › Fiscal (0.9.15).
        "documentoElo": "M 11 20.5 L 5.5 20.5 L 5.5 3.5 L 13.5 3.5 L 18 8 L 18 12 M 13.5 3.5 L 13.5 8 L 18 8 M 8.5 11 L 14.5 11 M 8.5 14 L 12 14 M 15.4 15.6 L 16.8 14.2 A 2 2 0 0 1 19.6 17 L 18.2 18.4 M 17.6 19 L 16.2 20.4 A 2 2 0 0 1 13.4 17.6 L 14.8 16.2 M 15.6 18.2 L 17.4 16.4",
        "documentoRelogio": "M 11.5 20.5 L 5.5 20.5 L 5.5 3.5 L 13.5 3.5 L 18 8 L 18 11 M 13.5 3.5 L 13.5 8 L 18 8 M 8.5 11 L 14.5 11 M 8.5 14 L 12 14 M 21.5 17 A 4 4 0 1 1 13.5 17 A 4 4 0 1 1 21.5 17 M 17.5 15 L 17.5 17 L 19 18",
        // Início (0.9.18, D-V6): a busca com colar (prancheta com +) e
        // copiar (duas folhas); Ordens de serviço = prancheta com o visto.
        // Peças usa a "chave" (a chave inglesa, acima).
        "colar": "M 9 2.5 L 15 2.5 A 1 1 0 0 1 16 3.5 L 16 5 A 1 1 0 0 1 15 6 L 9 6 A 1 1 0 0 1 8 5 L 8 3.5 A 1 1 0 0 1 9 2.5 Z M 16 4 L 17.5 4 A 2 2 0 0 1 19.5 6 L 19.5 11.5 M 11.5 21.5 L 6.5 21.5 A 2 2 0 0 1 4.5 19.5 L 4.5 6 A 2 2 0 0 1 6.5 4 L 8 4 M 8 10 L 15 10 M 8 13.5 L 12 13.5 M 21 17.5 A 4 4 0 1 1 13 17.5 A 4 4 0 1 1 21 17.5 M 17 15.7 L 17 19.3 M 15.2 17.5 L 18.8 17.5",
        "copiar": "M 10 8.5 L 19 8.5 A 2 2 0 0 1 21 10.5 L 21 19.5 A 2 2 0 0 1 19 21.5 L 10 21.5 A 2 2 0 0 1 8 19.5 L 8 10.5 A 2 2 0 0 1 10 8.5 Z M 5 15.5 A 2 2 0 0 1 3 13.5 L 3 4.5 A 2 2 0 0 1 5 2.5 L 14 2.5 A 2 2 0 0 1 16 4.5",
        // 024 (01 §6): os ícones dos modelos do dono. A estrelinha de fixar é vazia ou cheia, no mesmo tamanho.
        "etiqueta": "M 4 4.8 A 0.8 0.8 0 0 1 4.8 4 L 12 4 L 20.4 12.4 A 0.9 0.9 0 0 1 20.4 13.6 L 13.6 20.4 A 0.9 0.9 0 0 1 12.4 20.4 L 4 12 Z M 9.5 8.3 A 1.2 1.2 0 1 1 7.1 8.3 A 1.2 1.2 0 1 1 9.5 8.3",
        "importar": "M 12 3.5 L 12 14.5 M 7.5 10.3 L 12 14.8 L 16.5 10.3 M 4 15.5 L 4 18.5 A 2 2 0 0 0 6 20.5 L 18 20.5 A 2 2 0 0 0 20 18.5 L 20 15.5",
        "filtro": "M 4 4.5 L 20 4.5 L 14.2 12 L 14.2 19.8 L 9.8 17.4 L 9.8 12 Z",
        "estrelinha": "M 12 2.4 Q 14 10 21.6 12 Q 14 14 12 21.6 Q 10 14 2.4 12 Q 10 10 12 2.4 Z",
        "estrelinhaCheia": "M 12 2 Q 14.2 9.8 22 12 Q 14.2 14.2 12 22 Q 9.8 14.2 2 12 Q 9.8 9.8 12 2 Z",
        "casa": "M 3.8 11.2 L 12 4 L 20.2 11.2 M 6 9.6 L 6 20 L 18 20 L 18 9.6 M 10 20 L 10 14.2 L 14 14.2 L 14 20",
        "disquete": "M 4.5 4.5 L 15.8 4.5 L 19.5 8.2 L 19.5 19.5 L 4.5 19.5 Z M 8 4.5 L 8 9 L 14.4 9 L 14.4 4.5 M 7.7 19.5 L 7.7 13.3 L 16.3 13.3 L 16.3 19.5",
        "pasta": "M 3.5 18 L 3.5 6 A 1.5 1.5 0 0 1 5 4.5 L 9.4 4.5 L 11.4 7.2 L 19 7.2 A 1.5 1.5 0 0 1 20.5 8.7 L 20.5 18 A 1.5 1.5 0 0 1 19 19.5 L 5 19.5 A 1.5 1.5 0 0 1 3.5 18 Z",
        "cadeado": "M 6 10.5 L 18 10.5 L 18 20 L 6 20 Z M 8.4 10.5 L 8.4 7.6 A 3.6 3.6 0 0 1 15.6 7.6 L 15.6 10.5 M 12 14.2 L 12 16.4",
        "carro": "M 3.5 17 L 3.5 12.5 L 5.9 7 A 1.6 1.6 0 0 1 7.4 6 L 16.6 6 A 1.6 1.6 0 0 1 18.1 7 L 20.5 12.5 L 20.5 17 Z M 3.5 12.5 L 20.5 12.5 M 5.7 17 L 5.7 19.3 M 18.3 17 L 18.3 19.3 M 7 14.8 L 8.6 14.8 M 15.4 14.8 L 17 14.8",
        "velocimetro": "M 5 18.4 A 9 9 0 1 1 19 18.4 M 13.3 13.4 A 1.3 1.3 0 1 1 10.7 13.4 A 1.3 1.3 0 1 1 13.3 13.4 M 13 12.4 L 16.4 8.8",
        "sacola": "M 5 8 L 19 8 L 20 20.5 L 4 20.5 Z M 8.5 11 L 8.5 7 A 3.5 3.5 0 0 1 15.5 7 L 15.5 11",
        "luaFina": "M 15 3.9 A 8.8 8.8 0 1 0 19.8 15.2 A 7.4 7.4 0 1 1 15 3.9 Z",
        "prancheta": "M 9 2.5 L 15 2.5 A 1 1 0 0 1 16 3.5 L 16 5 A 1 1 0 0 1 15 6 L 9 6 A 1 1 0 0 1 8 5 L 8 3.5 A 1 1 0 0 1 9 2.5 Z M 16 4 L 17.5 4 A 2 2 0 0 1 19.5 6 L 19.5 19.5 A 2 2 0 0 1 17.5 21.5 L 6.5 21.5 A 2 2 0 0 1 4.5 19.5 L 4.5 6 A 2 2 0 0 1 6.5 4 L 8 4 M 9 14 L 11 16 L 15 12"
    })

    // 016 T078: no desenho por processador ("software"), o Shape do Qt não
    // respeita o recorte de quem o contém: numa lista rolada, a lixeira das
    // linhas fora da parte visível aparecia por cima do cabeçalho e do rodapé.
    // Nesse desenho, o mesmo traço sai num Canvas, que vira imagem e é recortado.
    readonly property bool porProcessador: GraphicsInfo.api === GraphicsInfo.Software

    Canvas {
        id: tela
        anchors.fill: parent
        visible: icone.porProcessador && traco !== ""
        enabled: false
        property string traco: icone.traco
        onTracoChanged: requestPaint()
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onPaint: {
            var c = getContext("2d")
            c.reset()
            if (!icone.porProcessador || traco === "")
                return
            // O mesmo que o ShapePath: só o desenho cresce (tamanho/24); o traço fica com a espessura dada.
            var k = icone.tamanho / 24
            c.scale(k, k)
            c.strokeStyle = icone.cor
            c.lineWidth = icone.espessura / k
            c.lineCap = "round"
            c.lineJoin = "round"
            c.path = traco
            if (icone.cheios[icone.nome] === true) {
                c.fillStyle = icone.cor
                c.fill()
            } else c.stroke()
        }
        Connections {
            target: icone
            function onCorChanged() { tela.requestPaint() }
            function onEspessuraChanged() { tela.requestPaint() }
            function onTamanhoChanged() { tela.requestPaint() }
            function onPorProcessadorChanged() { tela.requestPaint() }
        }
    }

    Shape {
        anchors.fill: parent
        visible: !icone.porProcessador && icone.traco !== ""
        // A camada (para suavizar as linhas) fica só no desenho normal: no
        // desenho por processador ("software"), com a tela em escala diferente
        // de 100%, o ícone com camada sai cortado (150%) ou some (200%).
        layer.enabled: !icone.porProcessador
        layer.samples: 4
        layer.smooth: true

        ShapePath {
            scale: Qt.size(icone.tamanho / 24, icone.tamanho / 24)
            strokeColor: icone.cor
            strokeWidth: icone.espessura
            fillColor: icone.cheios[icone.nome] === true ? icone.cor : "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: icone.traco }
        }
    }
}
