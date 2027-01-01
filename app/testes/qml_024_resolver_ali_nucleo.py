#!/usr/bin/env python3
"""024. O dado que falta, pedido no vão, da tela até o banco: o Main.qml, as telas, o Api e o núcleo de verdade.

- o caixa aberto a partir de Vender: uma linha só no banco, com o troco escrito, também no clique repetido;
- o CNPJ e o estado por quem não é gerente: a senha errada não grava nada; a certa grava só aquele dado, uma vez;
- Configurações, aberta embaixo com o CNPJ e o estado vazios, é salva depois sem apagar o que o pedido gravou;
- a senha do gerente não fica em objeto nenhum do programa, nem no banco.

O que a pessoa vê (o lugar, o foco, as frases) está em qml_024_resolver_ali.py; as regras do núcleo, em
nucleo/src/testes_loja_documentos.rs. Os dados são inventados.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_resolver_ali_nucleo.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import qml_017_saida_nucleo as lojas  # noqa: E402

# A conferência do CNPJ é do programa (app/src/ponte.rs), que aqui não roda.
SEM_CONFERIR = '    function ocupado() { return rodando > 0 }\n'
assert SEM_CONFERIR in lojas.SISTEMA
lojas.SISTEMA = lojas.SISTEMA.replace(SEM_CONFERIR, SEM_CONFERIR + """    function conferir_campo(tipo, texto) { return tipo !== "cpf" && texto.replace(/[^0-9]/g, "") === "11222333000181" }
""")

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "ResolverAliNucleo"
    when: windowShown
    width: 200; height: 100
@AJUDAS@
@NUCLEO@

    readonly property string cnpj: "11222333000181"
    function config(chave) { return numero("SELECT COUNT(*) FROM config WHERE chave = '" + chave + "' AND valor <> ''") }
    function comEsteValor(chave, valor) { return numero("SELECT COUNT(*) FROM config WHERE chave = '" + chave + "' AND valor = '" + valor + "'") }
    function oPedido() { return abertas().find(j => j.objectName === "resolverAli") || null }
    function pediu(titulo) {
        tryVerify(() => oPedido() && oPedido().opened, 5000, "o pedido não abriu: " + abertas().map(j => j.titulo) + " / " + telaAtual())
        compare(oPedido().titulo, titulo)
        verify(oPedido().noVao)
        tryVerify(() => w.janelinhaDoVao === oPedido() && !w.vaoAndando && livre(), 5000)
        quadros(oPedido().contentItem, 1)
        return oPedido()
    }
    function fechou() { tryVerify(() => oPedido() === null && w.janelinhasFechando.length === 0, 5000, "o pedido não fechou") }
    function digitar(rotulo, texto) {
        const c = todos(oPedido().contentItem, i => i.rotulo === rotulo && i.entrada && aVista(i))[0]
        verify(c, "sem o campo " + rotulo)
        c.focarSempre()
        tryVerify(() => c.entrada.activeFocus)
        for (const l of texto) keyClick(l)
        return c
    }
    // Vezes seguidas, sem dar tempo de nada.
    function tocarNoPedido(texto, vezes) {
        const b = todos(oPedido().contentItem, i => i.text === texto && i.clicked !== undefined && aVista(i))[0]
        verify(b, "sem o botão " + texto)
        passar(300)
        tryVerify(() => livre() && !w.vaoAndando, 3000)
        // O primeiro clique pode fechar o pedido. Os outros chegam à mesma posição da janela.
        const p = b.mapToItem(w.contentItem, b.width / 2, b.height / 2)
        for (let i = 0; i < (vezes || 1); ++i) mouseClick(w.contentItem, p.x, p.y, Qt.LeftButton, Qt.NoModifier, 0)
    }
    function chaves(cmd) { return Array.from(new Set(mandou(cmd).map(m => m.dados.chaveOperacao))).length }

    function test_o_caixa() {
        lojaNova(false, true)
        nucleo("entrar", {id: nucleo("usuarios_entrada").find(u => u.nome === "Ana").id, senha: ana})
        const ficha = nucleo("produto_novo")
        ficha.nome = "Lona de freio traseira MB 1620"
        ficha.custo = "93,00"
        ficha.estoqueInicial = "9"
        ficha.precos[0].preco = "186,00"
        ficha.precos[0].lucro = ""
        const peca = nucleo("produto_salvar", ficha).id
        nucleo("sair")
        ligarPrograma()
        compare(entrar("Caio", caixa), "")
        w.abrir("TelaVender")
        tryVerify(() => naTela("TelaVender") && !pilha().busy, 5000)
        const venda = pilha().currentItem
        venda.adicionar(peca, "1")
        tryVerify(() => !!venda.calculo, 5000)
        venda.abrirReceber()
        pediu("O caixa está fechado")
        compare(numero("SELECT COUNT(*) FROM caixa_sessao"), 0)
        digitar("Troco na gaveta", "150,00")
        tocarNoPedido("Abrir caixa", 3)
        fechou()
        compare([numero("SELECT COUNT(*) FROM caixa_sessao"), numero("SELECT valor_inicial FROM caixa_sessao"), chaves("caixa_abrir")], [1, 15000, 1], "O_CAIXA_NO_BANCO")
        // A venda segue de onde estava, e nada se vendeu sozinho.
        tryVerify(() => abertas().length === 1 && abertas()[0].opened && abertas()[0].titulo === "Receber R$ 186,00", 5000, abertas().map(j => j.titulo).join())
        compare([naTela("TelaVender"), venda.carrinho.length, numero("SELECT COUNT(*) FROM venda")], [true, 1, 0])
        compare(numero("SELECT COUNT(*) FROM auditoria WHERE acao = 'caixa.abrir'"), 1)
    }

    // A chave é uma por pedido: a resposta se perdeu, a pessoa toca de novo, e a gaveta não se abre outra vez.
    function test_a_resposta_que_se_perdeu() {
        lojaNova(false, true)
        ligarPrograma()
        compare(entrar("Caio", caixa), "")
        const voltou = []
        w.guiar("requisito:caixa.aberto", "", s => voltou.push(s), "")
        const p = pediu("O caixa está fechado")
        digitar("Troco na gaveta", "80")
        // O núcleo gravou, e a tela não soube.
        const primeiro = JSON.parse(Sistema.ligar("caixa_abrir", JSON.stringify({valor: "80", chaveOperacao: p._chave})))
        verify(primeiro.ok, primeiro.erro)
        tocarNoPedido("Abrir caixa")
        fechou()
        tryVerify(() => voltou.length === 1, 3000)
        compare([voltou[0], numero("SELECT COUNT(*) FROM caixa_sessao"), numero("SELECT valor_inicial FROM caixa_sessao")], [true, 1, 8000])
    }

    // O outro caixa já preencheu um dos dados. loja_documentos_salvar recusa deixar o outro faltando.
    function veioDeFora(chave, valor) {
        compare(Sistema.ligar("_sql", "INSERT OR REPLACE INTO config (chave, valor) VALUES ('" + chave + "', '" + valor + "')"), "ok")
        compare(comEsteValor(chave, valor), 1)
    }
    function test_os_documentos_com_a_senha_do_gerente_data() { return [{tag: "cnpj"}, {tag: "uf"}] }
    function test_os_documentos_com_a_senha_do_gerente(d) {
        lojaNova(false, true)
        const estado = d.tag === "uf"
        if (estado) veioDeFora("loja_cnpj", cnpj)
        else veioDeFora("loja_uf", "SC")
        ligarPrograma()
        compare(entrar("Caio", caixa), "")
        const voltou = []
        w.guiar(estado ? "requisito:loja.uf_cnpj" : "requisito:loja.cnpj", "", s => voltou.push(s), "")
        const p = pediu(estado ? "Falta o estado da loja" : "Falta o CNPJ da loja")
        if (estado) {
            const campo = achar("estadoDoPedido")
            campo.indice = campo.modelo.indexOf("SC")
            campo.escolhido()
        } else digitar("CNPJ da loja", cnpj)
        const senha = digitar("Senha do gerente", "errada-9")
        tocarNoPedido("Salvar", 2)
        tryVerify(() => senha.erro !== "" && Sistema.rodando === 0, 60000, "não disse que a senha não confere")
        verify(senha.texto === "")
        compare([config("loja_" + d.tag), p.opened, voltou.length], [0, true, 0], "GRAVOU_SEM_A_SENHA")
        compare(p.digitado, estado ? "SC" : cnpj)
        digitar("Senha do gerente", ana)
        tocarNoPedido("Salvar", 3)
        acabou()
        fechou()
        tryVerify(() => voltou.length === 1, 3000)
        compare([voltou[0], comEsteValor("loja_cnpj", cnpj), comEsteValor("loja_uf", "SC"), chaves("loja_documentos_salvar")], [true, 1, 1, 1])
        compare(numero("SELECT COUNT(*) FROM auditoria WHERE acao = 'loja.documentos'"), 1)
        const liberacoes = mandou("gerente_liberar")
        compare(liberacoes.length, 2)
        for (const pedido of liberacoes) {
            compare(pedido.dados.comando, "loja_documentos_salvar")
            compare(pedido.dados.dados, mandou("loja_documentos_salvar")[0].dados)
        }
        // A liberação valeu só para aquilo: ele continua sem poder mudar as configurações.
        verify(!w.estado.usuario.gerente)
        verify(!JSON.parse(Sistema.ligar("loja_documentos_salvar", JSON.stringify({requisito: "loja.uf_cnpj", uf: "PR", chaveOperacao: "outra"}))).ok || comEsteValor("loja_uf", "SC") === 1)
        compare(comEsteValor("loja_uf", "SC"), 1)
        for (const s of [ana, "errada-9"]) {
            compare(ondeEsta(s), [], "A_SENHA_FICOU")
            compare(Sistema.mandados.filter(m => m.cmd !== "gerente_liberar" && JSON.stringify(m.dados).includes(s)).map(m => m.cmd), [])
            compare(numero("SELECT (SELECT COUNT(*) FROM trabalho WHERE estado_json LIKE '%" + s + "%') + (SELECT COUNT(*) FROM auditoria WHERE detalhes LIKE '%" + s + "%')"), 0, "A_SENHA_NO_BANCO")
        }
    }

    // Aberta com os dois vazios, Configurações espera embaixo enquanto o pedido grava; salva depois, não apaga nada.
    function test_configuracoes_com_o_valor_velho() {
        lojaNova(false, false)
        ligarPrograma()
        compare(entrar("Ana", ana), "")
        w.abrir("TelaConfiguracoes", {secao: "loja"})
        tryVerify(() => naTela("TelaConfiguracoes") && !pilha().busy, 5000)
        const c = pilha().currentItem
        w.abrir("TelaRascunhos")
        tryVerify(() => naTela("TelaRascunhos") && !pilha().busy, 5000)
        veioDeFora("loja_uf", "PR")
        w.guiar("requisito:loja.cnpj", "", s => {}, "")
        pediu("Falta o CNPJ da loja")
        digitar("CNPJ da loja", cnpj)
        tocarNoPedido("Salvar")
        fechou()
        compare([comEsteValor("loja_cnpj", cnpj), comEsteValor("loja_uf", "PR")], [1, 1])
        w.voltar()
        tryVerify(() => pilha().currentItem === c && !pilha().busy, 5000)
        c.salvarAVista()
        acabou()
        compare(mandou("config_salvar").length, 1, "não salvou")
        compare([comEsteValor("loja_cnpj", cnpj), comEsteValor("loja_uf", "PR")], [1, 1], "APAGOU")
    }
}
"""

if __name__ == "__main__":
    raise SystemExit(lojas.main(CENA, "ResolverAliNucleo"))
