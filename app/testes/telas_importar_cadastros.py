#!/usr/bin/env python3
"""Roteiro de tela do lote 2 da fase 4: "Importar cadastros por XML".

Abre o Rustinho de verdade numa tela virtual (Xvfb), com uma pasta pessoal
temporária (a nota de compra de exemplo e a nota de venda da loja em Downloads),
e confere pelos textos da tela e pelo banco:

  PEND-38/H02 e DP-52 (b) (item 02)
    1. a caixa vê o pedido da senha do gerente ANTES de escolher arquivos;
    2. desistindo, a tela fecha sem ler nada;
    3. com a senha, escolhe e a prévia lê (a chamada protegida passa) sem uma
       segunda senha;
    4. o gerente não vê o pedido;
    5. pela faixa de Peças, as pendências abrem sem senha, no assistente
       (TelaPendenciasXml), e a janelinha da importação não abre junto.
  024 T119 (decisão do dono de 19/12, que vence a D22)
    7. pelo Importar XML, a janelinha tem a aba "Pendências de identificação ·
       1": o mesmo item, com as peças parecidas; o Enter na candidata resolve,
       num lote de uma pendência só, que o assistente também desfaz.
  A07 (item 06), migrado na T038 da 016 para o assistente
    6. ligar o item à peça desativada ("Vale o código do fornecedor", sem
       "Reativar") é recusado com a mensagem "está desativada. Reative a peça ou
       escolha outra." na própria escolha, e nada muda (a pendência continua
       aberta, a peça continua desativada, nenhum lote). O botão "Abrir a peça"
       foi tirado de propósito (D22: a peça desativada vira escolha "Reativar a
       peça / Escolher outra peça / Cadastrar como nova" no assistente). Depois,
       "Vale o código de barras" resolve a pendência num lote de escolhas, sem
       a senha do gerente.

O que a tela NÃO confere aqui, e onde está provado: as notas de teste são
assinadas pela PKI de teste, e o programa de tela recusa abrir se for montado
com as âncoras de teste (PEND-09, `app/src/main.rs`). Então a prévia não aceita
estas notas pela tela (aparecem como ignoradas). O conteúdo da prévia nova
(peças que mudam, pendências por motivo) e o cadastro com a senha da tela estão
provados no núcleo: `importar::testes::o3_previa_igual_ao_resultado` e
`caracterizacao_dev33::pend38_senha_da_tela_vale_so_para_trazer_cadastros`. A
prévia com notas reais na tela é da campanha L5/L6.

    python3 app/testes/telas_importar_cadastros.py [pasta para as fotos]
    RUSTINHO_TELA=:94 python3 app/testes/telas_importar_cadastros.py
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ.setdefault("RUSTINHO_TELA", ":84")
import telas_d09 as base  # noqa: E402
import telas_navegacao_guiada as nav  # noqa: E402
from telas_pendencias_xml_016 import monte  # noqa: E402
from telas_d09 import PROGRAMA, RAIZ  # noqa: E402
import tela_virtual  # noqa: E402

base.TELA = os.environ["RUSTINHO_TELA"]
nav.TELA = base.TELA
TELA = base.TELA
NOTA_LOJA = os.path.join(RAIZ, "nucleo", "tests", "pki", "xml", "venda_da_loja_sem_protocolo.xml")
PEDIDO_DA_TELA = "Importar cadastros: autorize o acesso"
PEDIDO_SENHA = "Senha do gerente"


def linha_do_despejo(r, prefixo):
    """O valor da última linha do despejo com esse prefixo (MODELO:, GEO:<nome>:...), ou None."""
    v = [t[len(prefixo):] for _, _, t in r.textos() if t.startswith(prefixo)]
    return v[-1] if v else None


def pagina_do_assistente(r):
    """A página do assistente de pendências (linha MODELO: do despejo), ou None se ele não está em cima."""
    m = linha_do_despejo(r, "MODELO:")
    return m.partition(":")[0] if m is not None else None


def esperar_ate(condicao, segundos):
    fim = time.monotonic() + segundos
    while time.monotonic() < fim:
        if condicao():
            return True
        time.sleep(0.5)
    return bool(condicao())


def clicar_obj(r, nome):
    """Clica no centro do item com esse objectName (as linhas GEO: trazem o centro nas duas primeiras colunas)."""
    for x, y, t in r.textos():
        if t.startswith(f"GEO:{nome}:"):
            xdo("mousemove", str(int(x)), str(int(y)), "click", "1")
            time.sleep(1.0)
            return True
    return False


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), check=True)


def por_fora(pasta, sql):
    """SQL na loja de teste pelo núcleo (os gatilhos da troca usam as funções do Rustinho)."""
    base._aux_nucleo.executar("estavel", "executar_por_fora", {"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_SQL": sql}, raiz=RAIZ)


def casa_com_as_notas(raiz):
    casa = tempfile.mkdtemp(prefix="casa-", dir=raiz)
    os.makedirs(os.path.join(casa, "Downloads"))
    shutil.copy(nav.EXEMPLO, os.path.join(casa, "Downloads", "compra.xml"))
    shutil.copy(NOTA_LOJA, os.path.join(casa, "Downloads", "venda.xml"))
    return casa


def um(pasta, sql, *p):
    return nav.banco(pasta, sql, *p)[0][0]


def main():
    for p in ("Xvfb", "xdotool", "import", "convert"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-importar-")
    os.makedirs(fotos, exist_ok=True)
    raiz = tempfile.mkdtemp(prefix="rustinho-importar-")
    pasta = os.path.join(raiz, "loja")
    modelo = os.path.join(raiz, "loja-modelo")
    os.makedirs(modelo)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    certo = True

    def ok(nome, condicao, foto=""):
        nonlocal certo
        print(("✔ " if condicao else "✘ ") + nome + ("" if condicao else f" (foto: {foto})"))
        certo &= bool(condicao)

    # Cenário M: o rolamento (ligado ao FAG-32206) sem código de barras; o OL5W30
    # sem vínculo (vira peça nova, para "Peças do fornecedor" vir marcada).
    cenario_m = ("UPDATE produto SET codigo_barras = '' WHERE nome = 'ROLAMENTO RODA TRASEIRA 32206';"
                 "DELETE FROM produto_gtin WHERE gtin = '7891234567895';"
                 "DELETE FROM produto_fornecedor WHERE codigo = 'OL5W30';")
    # Cenário P: o FAG-32206 ligado a outra peça (conflito com o GTIN do rolamento).
    cenario_p = ("UPDATE produto_fornecedor SET produto_id = (SELECT id FROM produto WHERE nome = 'Pastilha de freio')"
                 " WHERE codigo = 'FAG-32206';"
                 "DELETE FROM produto_fornecedor WHERE codigo = 'OL5W30';")
    try:
        base.montar_loja(modelo)
        por_fora(modelo, "UPDATE config SET valor = '11444777000161' WHERE chave = 'loja_cnpj';")

        def loja_nova(sql):
            shutil.rmtree(pasta, ignore_errors=True)
            shutil.copytree(modelo, pasta)
            por_fora(pasta, sql)

        casa = casa_com_as_notas(raiz)

        # -------- 1 e 2: a caixa vê o pedido antes; desistindo, nada é lido --------
        loja_nova(cenario_m)
        r = nav.Rustinho(pasta, "TelaPecas", {}, fotos, "1-caixa-desiste", casa)
        try:
            r.entrar("Bia")
            ok("1: Importar XML", r.clicar("Importar XML"), r.foto("-0"))
            ok("1: a caixa vê o pedido da senha antes dos arquivos", r.esperar(PEDIDO_DA_TELA), r.foto("-1"))
            ok("1: sem a escolha de arquivos ainda", not r.tem("Escolher arquivos"), r.foto("-1b"))
            xdo("key", "Escape")
            time.sleep(1.5)
            f = r.foto("-2")
            ok("2: desistindo, a tela fecha", not r.tem("Importar cadastros por XML") and not r.tem(PEDIDO_DA_TELA), f)
            ok("2: nada foi lido nem gravado", um(pasta, "SELECT COUNT(*) FROM auditoria WHERE acao = 'gerente.liberar'") == 0, f)
        finally:
            r.fechar()

        # -------- 3: com a senha, a prévia lê sem uma segunda senha --------
        loja_nova(cenario_m)
        r = nav.Rustinho(pasta, "TelaPecas", {}, fotos, "3-caixa-le", casa)
        try:
            r.entrar("Bia")
            r.senha_da_tela = base.SENHA["Ana"]
            r.escolher_pasta()
            ok("3: pediu a senha ao abrir", getattr(r, "pediu_senha_da_tela", False), r.foto("-1"))
            # A prévia (consulta do gerente, T-2) passou com a senha da tela: mostra o
            # que leu (as notas de teste aparecem como ignoradas; veja a nota acima).
            ok("3: a prévia leu com a senha da tela", r.esperar("arquivos ignorados"), r.foto("-2"))
            # 024 T118: sem nota nenhuma, ela para no passo da leitura, diz isso e não oferece cadastrar.
            ok("3: sem nota que sirva, diz e oferece escolher outros arquivos",
               r.tem("Não encontrei nenhuma nota nestes arquivos.") and r.tem("Escolher outros arquivos")
               and not r.tem("Ver prévia"), r.foto("-2a"))
            ok("3: sem uma segunda senha", not r.tem("Senha do gerente"), r.foto("-2b"))
            ok("3: uma liberação só, a da tela",
               um(pasta, "SELECT COUNT(*) FROM auditoria WHERE acao = 'gerente.liberar' AND detalhes LIKE '%nesta tela%'") == 1)
        finally:
            r.fechar()

        # -------- 4: o gerente não vê o pedido --------
        loja_nova(cenario_m)
        r = nav.Rustinho(pasta, "TelaPecas", {}, fotos, "4-gerente", casa)
        try:
            r.entrar("Ana")
            ok("4: Importar XML", r.clicar("Importar XML"), r.foto("-0"))
            time.sleep(1.5)
            f = r.foto("-1")
            ok("4: o gerente vai direto para a escolha dos arquivos", r.tem("Escolher arquivos") and not r.tem(PEDIDO_DA_TELA), f)
        finally:
            r.fechar()

        # -------- 5 e 6: a pendência (posta direto no banco) e a peça desativada --------
        loja_nova(cenario_p)
        rolamento = um(pasta, "SELECT id FROM produto WHERE nome = 'ROLAMENTO RODA TRASEIRA 32206'")
        pastilha = um(pasta, "SELECT id FROM produto WHERE nome = 'Pastilha de freio'")
        fornecedor = um(pasta, "SELECT id FROM pessoa WHERE documento = '11222333000181'")
        pendencia = ("INSERT INTO xml_pendencia_identificacao (id, fornecedor_id, fornecedor_documento, fornecedor_nome,"
                        " chave_nfe, numero_nfe, emissao_nfe, codigo_fornecedor, codigo_compacto, gtin_comercial,"
                        " origem_comercial, gtin_tributavel, origem_tributavel, gtins_json, descricao, descricao_compacta,"
                        " ncm, cest, cfop, unidade, origem_fiscal, cst_icms, cst_pis, quantidade, valor_unitario, motivo,"
                        " candidatos_json, situacao, criado_em) VALUES ('l2-pend', "
                        f"'{fornecedor}', '11222333000181', 'DISTRIBUIDORA DE AUTOPECAS EXEMPLO LTDA', '', '1', '2026-11-01',"
                        " 'FAG-32206', 'fag32206', '7891234567895', 'cEAN', '', '', '[]', 'ROLAMENTO RODA TRASEIRA 32206',"
                        " 'rolamentorodatraseira32206', '84822010', '', '5102', 'PC', 0, '00', '01', 1000, 5000,"
                        f" 'conflito_gtin_fornecedor', '[\"{rolamento}\",\"{pastilha}\"]', 'pendente', '2026-11-12T00:00:00Z');")
        por_fora(pasta, pendencia + " UPDATE produto SET ativo = 0 WHERE nome = 'Pastilha de freio';")
        r = nav.Rustinho(pasta, "TelaPecas", {}, fotos, "5-6-pendencias", casa)
        try:
            r.entrar("Bia")
            ok("5: tocar na pílula das pendências, em Peças", esperar_ate(lambda: any(re.fullmatch(r"\d+ pendências? XML", t) for _, _, t in r.textos()), 10) and clicar_obj(r, "botaoPendenciasXml"), r.foto("-faixa"))
            # 5: a faixa de Peças abre o assistente (porta única, D22), sem a senha: a aba da janelinha acabou.
            abriu = esperar_ate(lambda: pagina_do_assistente(r) == "triagem" and not r.tem("Separando os itens"), 15)
            f = r.foto("-1")
            ok("5: as pendências abrem sem senha, no assistente", abriu and not r.tem(PEDIDO_DA_TELA)
               and not r.tem(PEDIDO_SENHA), f)
            ok("5: a faixa abre o assistente, e não a janelinha da importação",
               not r.tem("Importar cadastros por XML") and linha_do_despejo(r, "GEO:abaPendencias:") is None, f)
            # 6: o conflito (o GTIN aponta o rolamento; o FAG-32206, a Pastilha desativada) vira uma escolha.
            ok("6: o conflito aparece como 1 escolha", monte(r.textos(), "Escolhas", 1, "precisa da sua escolha"), f)
            clicar_obj(r, "botaoComecarEscolhas")
            na_escolha = esperar_ate(lambda: pagina_do_assistente(r) == "escolhas", 6)
            f = r.foto("-2")
            ok("6: a pergunta do conflito, com as duas peças",
               na_escolha and r.tem("O código de barras aponta para uma peça e o código do fornecedor para outra")
               and r.tem("Vale o código de barras") and r.tem("Vale o código do fornecedor"), f)
            # "Vale o código do fornecedor" = ligar à Pastilha, desativada, sem "Reativar": o lote recusa a linha.
            xdo("key", "2")
            time.sleep(0.5)
            xdo("key", "Return")
            recusou = r.esperar("está desativada", 8)
            f = r.foto("-3")
            ok("6: a mensagem da peça desativada, na escolha", recusou and r.tem("Reative a peça ou escolha outra")
               and linha_do_despejo(r, "GEO:erroEscolha:") is not None, f)
            ok("6: o \"Abrir a peça\" não existe mais (D22: a peça desativada se resolve na escolha)",
               not r.tem("Abrir a peça"), f)
            ok("6: nada mudou: a pendência aberta, a Pastilha desativada, nenhum lote",
               um(pasta, "SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE situacao = 'pendente'") == 1
               and um(pasta, "SELECT ativo FROM produto WHERE id = ?", pastilha) == 0
               and um(pasta, "SELECT COUNT(*) FROM xml_lote") == 0)
            # "Vale o código de barras" = ligar ao rolamento, ativo: a escolha é gravada, sem a senha do gerente.
            xdo("key", "1")
            time.sleep(0.5)
            xdo("key", "Return")
            resolveu = esperar_ate(lambda: um(pasta, "SELECT COUNT(*) FROM xml_pendencia_identificacao"
                                                     " WHERE situacao = 'pendente'") == 0, 10)
            f = r.foto("-4")
            ok("6: \"Vale o código de barras\" resolve a pendência num lote de escolhas, sem senha",
               resolveu and um(pasta, "SELECT COUNT(*) FROM xml_lote WHERE tipo = 'escolhas'") == 1
               and not r.tem(PEDIDO_SENHA), f)
            ok("6: o FAG-32206 passou para o rolamento",
               [x[0] for x in nav.banco(pasta, "SELECT produto_id FROM produto_fornecedor WHERE codigo = 'FAG-32206'")]
               == [rolamento])
        finally:
            r.fechar()

        # -------- 7 (024 T119): a mesma pendência, pela aba da importação --------
        loja_nova(cenario_p)
        por_fora(pasta, pendencia)
        r = nav.Rustinho(pasta, "TelaPecas", {}, fotos, "7-aba", casa)
        try:
            r.entrar("Ana")
            ok("7: Importar XML", r.clicar("Importar XML"), r.foto("-0"))
            na_aba = r.esperar("Pendências de identificação · 1") and r.clicar("Pendências de identificação · 1")
            mostrou = na_aba and r.esperar("Abrir pendência")
            f = r.foto("-1")
            ok("7: a aba mostra o item que espera", mostrou and r.tem("ROLAMENTO RODA TRASEIRA 32206"), f)
            time.sleep(0.6)
            xdo("key", "Return")
            abriu = r.esperar("Peças candidatas no cadastro")
            f = r.foto("-2")
            ok("7: aberto, com as peças parecidas e os outros caminhos",
               abriu and r.tem("Usar dados do XML") and r.tem("Descartar") and r.tem("Escolher peça existente"), f)
            ok("7: abrir não decide nada", um(pasta, "SELECT COUNT(*) FROM xml_lote") == 0)
            time.sleep(0.6)
            xdo("key", "Return")
            resolveu = esperar_ate(lambda: um(pasta, "SELECT COUNT(*) FROM xml_pendencia_identificacao"
                                                     " WHERE situacao = 'pendente'") == 0, 10)
            f = r.foto("-3")
            ok("7: associar resolve, num lote só dela, sem senha",
               resolveu and um(pasta, "SELECT COUNT(*) FROM xml_lote") == 1 and not r.tem(PEDIDO_SENHA), f)
            ok("7: e a aba fica vazia", r.esperar("Nenhuma pendência"), f)
        finally:
            r.fechar()
    finally:
        xvfb.terminate()
        shutil.rmtree(raiz, ignore_errors=True)
    print("fotos em", fotos)
    sys.exit(0 if certo else 1)


if __name__ == "__main__":
    main()
