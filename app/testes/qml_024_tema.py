#!/usr/bin/env python3
"""024 T060. Os nomes novos do Tema, e cada nome de antes como apelido de um deles, nos quatro modos.

- todo nome do sistema de desenho (01 §2, §3 e §4) existe, com o tipo certo;
- cada apelido vale o mesmo que o nome novo: tela que ainda usa o antigo não fica de outra cor;
- `atencao` agora é a cor do texto; o fundo que tinha esse nome é `atencaoFundo`, até virar `selo.atencao.fundo`;
- nenhuma letra abaixo de 13; as letras do tema são as que vêm no programa;
- a escolha do tema salva antes continua valendo.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_tema.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

CENA = """
import QtQuick
import QtTest
import rustinho

TestCase {
    name: "Tema024"
    readonly property var modos: ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]
    readonly property var cores: ["fundoAlto", "fundo", "fundoBaixo", "cartao", "janelinhaFim", "destaqueInicio",
        "destaqueFim", "zebra", "cabecalhoInicio", "cabecalhoFim", "selecao", "circulo", "campo", "contornoCampo",
        "contornoLeve", "secundario", "secundarioSobre", "tinta", "tintaSuave", "acao", "acaoInicio", "acaoFim",
        "sobreAcao", "acaoViva", "foco", "erro", "atencao", "certo", "buscaFundo", "buscaFundoFim", "buscaContorno",
        "estrela", "nomeSaudacao", "corSombra", "veu"]
    readonly property var apelidos: ({azul: "zebra", verde: "zebra", rosa: "selecao", amarelo: "cabecalhoInicio",
        papel: "campo", apagado: "tintaSuave", dica: "tintaSuave", dourado: "atencao", verdeEscuro: "certo",
        vermelho: "erro", azulEscuro: "acao", principal: "acao", atual: "acao", claro: "sobreAcao",
        sobrePrincipal: "sobreAcao", tintaAtual: "sobreAcao", cartaoDestaque: "destaqueInicio",
        cartaoEscolha: "destaqueInicio", botao: "zebra", campoFixo: "zebra", bordaCampo: "contornoCampo",
        buscaBorda: "buscaContorno", buscaLuz: "acaoViva"})
    readonly property var medidas: ["margem", "entreCartoes", "entreNumeros", "raioNumero", "raioCampo", "raioMarcar",
        "botao", "botaoPequeno", "aba", "subaba", "campo", "busca", "buscaInicio", "linha", "linhaDupla", "rotuloValor",
        "cabecalhoLista", "numero", "selo", "seta", "setaJanelinha", "marcar", "alvo", "pilulaInicio", "folgaJanelinha",
        "janelinhaSenha", "janelinha", "janelinhaLista", "janelinhaMaxima", "ficha"]
    readonly property var letras: ["saudacao", "nome", "titulo", "tituloJanelinha", "subtitulo", "tituloCartao", "numero",
        "corpo", "lista", "apoio", "rotulo", "selo"]

    function cor(c) { return c !== undefined && c.r !== undefined }

    function test_nomes_data() { return modos.map(m => ({tag: m})) }
    function test_nomes(d) {
        Tema.tema = d.tag
        for (const n of cores)
            verify(cor(Tema[n]), "falta a cor " + n)
        for (const [antigo, novo] of Object.entries(apelidos))
            verify(cor(Tema[antigo]) && Qt.colorEqual(Tema[antigo], Tema[novo]),
                   antigo + " " + Tema[antigo] + " não é " + novo + " " + Tema[novo])
        for (const n of ["certo", "atencao", "erro", "neutro", "perigo"])
            verify(Tema.selo && Tema.selo[n] && Tema.paletas.contraste(Tema.selo[n].fundo, Tema.selo[n].texto) >= 4.5, "selo " + n)
        for (const n of ["fechado", "aberto"])
            verify(Tema.olho && Tema.olho[n] && Tema.paletas.contraste(Tema.olho[n].meio, Tema.olho[n].desenho) >= 3, "olho " + n)
        verify(cor(Tema.atencaoFundo) && Tema.paletas.contraste(Tema.atencao, Tema.atencaoFundo) >= 4.5, "atencaoFundo")
        verify(Tema.sombraLeve.desfoque > 0 && Tema.sombraJanelinha.desfoque > Tema.sombraLeve.desfoque, "sombras")
    }

    function test_medidas() {
        compare([Tema.e1, Tema.e2, Tema.e3, Tema.e4, Tema.e5, Tema.e6].join(), "4,8,12,16,20,26")
        compare(Tema.raioCartao, 24)
        for (const n of medidas)
            verify(Tema.medida && Tema.medida[n] > 0, "falta a medida " + n)
        const margens = []
        for (const [w, h] of [[1366, 768], [1000, 768], [400, 800]]) {
            Tema.largura = w; Tema.altura = h
            margens.push(Tema.medida.margem)
        }
        compare(margens.join(), "56,32,14")
        const alturas = []
        for (const h of [900, 768, 500]) {
            Tema.largura = 1366; Tema.altura = h
            alturas.push(Tema.medida.busca + "/" + Tema.medida.numero + "/" + Tema.letra.titulo.pixelSize)
        }
        compare(alturas.join(), "52/86/44,44/72/44,52/86/30")
        Tema.largura = 400; Tema.altura = 800
        compare(Tema.letra.titulo.pixelSize + "/" + Tema.letra.saudacao.pixelSize, "34/34")
        Tema.largura = 1280; Tema.altura = 760
    }

    function test_letras() {
        for (const n of letras) {
            const f = Tema.letra ? Tema.letra[n] : undefined
            verify(f && f.pixelSize >= 13, "falta a letra " + n)
            verify([Tema.titulo, Tema.texto, Tema.serifa].includes(f.family) && f.family !== "", n + ": " + f.family)
        }
        verify(Tema.letra.nome.italic && Tema.letra.subtitulo.italic && !Tema.letra.titulo.italic)
    }

    function test_escolha_salva_data() {
        return [["dely", "dely"], ["dely_noite", "dely-noite"], ["cerejeira", "cerejeira"],
                ["cerejeira_noite", "cerejeira-noite"], ["amoled", "dely-noite"], ["roxo", "dely-noite"], ["", "dely"]]
            .map(p => ({tag: p[0] || "vazio", salvo: p[0], usa: p[1]}))
    }
    function test_escolha_salva(d) {
        Tema.tema = d.salvo
        verify(Qt.colorEqual(Tema.fundo, Tema.paletas.modos[d.usa].fundo) && Qt.colorEqual(Tema.principal, Tema.paletas.modos[d.usa].acao))
    }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    raise SystemExit(bancada.rodar(raiz, CENA, casos=sys.argv[2:]))
