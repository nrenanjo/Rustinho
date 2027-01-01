"""Prova de desktop no executor isolado, com loja criada na interface e sem serviço simulado."""

import os
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager

os.environ.setdefault("RUSTINHO_TELA", ":182")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_dev2_protocolo4 as d
import tela_virtual


def aguardar(rr, texto):
    t = d.esperar(rr, lambda x: d.tem_texto(x, texto), 20)
    if not d.tem_texto(t, texto):
        raise AssertionError(f"Faltou {texto}")
    time.sleep(0.3)
    return t


def clicar(rr, texto):
    aguardar(rr, texto)
    if not rr.clicar(texto):
        raise AssertionError(f"Não foi possível clicar em {texto}")


def autorizar(rr, texto):
    aguardar(rr, texto)
    d.digitar(d.base.SENHA["Ana"])
    clicar(rr, "Liberar")


def conferir_botao_taxa(textos, ativo):
    # O botão existe nos dois estados. Conferir o campo "ativo" do registro de toque.
    estados = [s.rsplit("|", 1)[-1] for _, _, s in textos
               if s.startswith("TOQUE:botao|") and "|Salvar taxa|" in s]
    assert estados == [str(int(ativo))], f"Salvar taxa, esperado ativo={ativo}, encontrado {estados}"


def comissao_coberta(textos):
    visiveis = d.textos_limpos(textos)
    return "R$ •••,••" in visiveis and not any("R$ 0,00" in s for s in visiveis)


def luz_no_cartao(captura, x, y):
    # A posição informada pelo Qt pode já ter mudado na hora da consulta.
    # Na captura do tema padrão, o contorno rosa precisa cercar o título.
    from PIL import Image
    with Image.open(captura) as tela:
        def aceso(i):
            r, g, b = tela.getpixel((x, i))[:3]
            return r > 200 and b > 140 and r - g > 65
        assert any(aceso(i) for i in range(max(0,y-48),y)), "A luz ficou fora do cartão"
        assert any(aceso(i) for i in range(y,min(y+200,tela.height))), "Faltou a borda inferior"


def criar_gerente(loja, fotos, logs):
    import telas_beta_t022_gerentes as gerentes

    nome, senha = "Lia", "teste-lia-016"
    criada, detalhe = gerentes.criar_pela_ficha(loja, fotos, logs, nome, senha, True)
    assert criada, detalhe
    pessoa = d.banco(loja, "SELECT id FROM usuario WHERE nome=? AND ativo=1 AND gerente=1", nome)
    d.base.SENHA[nome] = senha
    return pessoa


def retirada_na_tela(loja, fotos, logs, pessoa, reconectar=None):
    rr = d.u.Rustinho(loja, "TelaUsuarios", {}, fotos, "retirar-cargo")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        clicar(rr, "Lia")
        clicar(rr, "Passar para caixa")
        aguardar(rr, "A senha antiga ainda pode abrir as cópias anteriores")
        aguardar(rr, "continua como caixa com a mesma senha")
        d.digitar(d.base.SENHA["Ana"])
        d.base.xdo("key", "Return")
        aguardar(rr, "Acesso atualizado")
        if reconectar:
            aguardar(rr, "Aguardando confirmação de " + d.NOME_NOVO + ".")
            rr.foto("-pendente")
            reconectar()
        aguardar(rr, "Todos os caixas confirmaram.")
        rr.foto("-confirmada")
        assert d.banco(loja, "SELECT COUNT(*) FROM usuario WHERE id=? AND ativo=1 AND gerente=0", pessoa) == 1
    except Exception:
        rr.foto("-falha")
        raise
    finally:
        rr.fechar()


def comissao_apos_retirada(loja, fotos, logs):
    """A mesma senha identifica a pessoa ao entrar e perde o poder de liberar a Comissão."""
    nome = "Lia"
    rr = d.u.Rustinho(loja, "TelaConfiguracoes", {"secao": "comissao"}, fotos, "comissao-apos-retirada")
    logs.append(rr.saida)
    try:
        rr.entrar(nome)
        autorizar(rr, "Configurações da loja")
        autorizar(rr, "Comissão: autorize")
        aguardar(rr, "Taxa de Lia")
        clicar(rr, "Ver outra pessoa")
        aguardar(rr, "Consultar a comissão de outra pessoa")
        d.digitar(d.base.SENHA[nome])
        clicar(rr, "Liberar")
        t = aguardar(rr, "Senha do gerente errada.")
        assert not d.tem_texto(t, "Voltar à minha")
        assert not d.tem_texto(t, "Taxa de Ana")
        rr.foto("-recusada")
        autorizar(rr, "Consultar a comissão de outra pessoa")
        aguardar(rr, "Voltar à minha")
        clicar(rr, "Ana")
        aguardar(rr, "Taxa de Ana")
        clicar(rr, "Voltar à minha")
        aguardar(rr, "Taxa de Lia")
    except Exception:
        rr.foto("-falha")
        raise
    finally:
        rr.fechar()
    print("A mesma senha abriu a conta de caixa e foi recusada para ver a comissão alheia.")


def executar():
    loja = tempfile.mkdtemp(prefix="comissao-loja-")
    fotos = tempfile.mkdtemp(prefix="comissao-tela-")
    print("Capturas em", fotos, flush=True)
    logs = []

    @contextmanager
    def tela(nome, props, pessoa, senha):
        rr = d.u.Rustinho(loja, nome, props, fotos, nome)
        logs.append(rr.saida)
        try:
            d.base.SENHA[pessoa] = senha
            rr.entrar(pessoa)
            yield rr
        except Exception:
            rr.foto("-falha")
            raise
        finally:
            rr.fechar()

    # Avançar pelo Enter acompanha a rolagem dos campos quando a janela é baixa.
    rr = d.u.Rustinho(loja, "TelaInicio", {}, fotos, "cadastro")
    logs.append(rr.saida)
    try:
        aguardar(rr, "Nome da loja")
        assert d.clicar_abaixo(rr, "Nome da loja")
        for valor in ("Loja de teste", "", "Ana", d.base.SENHA["Ana"], d.base.SENHA["Ana"]):
            if valor:
                d.digitar(valor)
            d.base.xdo("key", "Return")
            time.sleep(0.45)
        clicar(rr, "Anotei")
        # 0.9.20: o Início fica à vista em volta do vão. O "Anotei" valeu quando a janelinha do código sai da tela.
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Usuários") and not d.tem_texto(x, "Anotei"), 20)
        assert d.tem_texto(t, "Usuários") and not d.tem_texto(t, "Anotei"), "a janelinha do código não fechou"
    finally:
        rr.fechar()
    with tela("TelaUsuarios", {"comecarNovo": True}, "Ana", d.base.SENHA["Ana"]) as rr:
        clicar(rr, "Como aparece na tela de entrada")
        d.digitar("Bia")
        clicar(rr, "Pelo menos 4 caracteres")
        d.digitar("caixa-teste")
        clicar(rr, "Repita a senha")
        d.digitar("caixa-teste")
        clicar(rr, "Salvar")
        aguardar(rr, "Usuário criado")
        assert not d.tem_texto(rr.textos(), "Comissão nas vendas")
    consulta = "SELECT comissao FROM usuario WHERE nome = ?"
    with tela("TelaConfiguracoes", {"secao": "comissao"}, "Bia", "caixa-teste") as rr:
        autorizar(rr, "Configurações da loja")
        autorizar(rr, "Comissão: autorize")
        t = aguardar(rr, "Taxa de Bia")
        assert d.tem_texto(t, "Mostrar valores") and comissao_coberta(t)
        rr.foto("-propria")
        assert d.trazer_a_vista(rr, "Salvar taxa")
        assert d.clicar_abaixo(rr, "Taxa de Bia")
        # T121. Mesmo com foco, a taxa coberta não recebe o dígito nem habilita a gravação.
        d.digitar("7")
        t = rr.textos()
        conferir_botao_taxa(t, False)
        assert comissao_coberta(t) and not d.tem_texto(t, "Senha do gerente")
        assert d.banco(loja, consulta, "Bia") is None
        clicar(rr, "Mostrar valores")
        rr.autorizar_olho(lambda tx: d.tem_texto(tx, "Mostrar os dados protegidos") and comissao_coberta(tx))
        t = aguardar(rr, "R$ 0,00")
        assert "R$ 0,00" in d.textos_limpos(t) and d.tem_texto(t, "Esconder valores")
        conferir_botao_taxa(t, False)
        assert d.clicar_abaixo(rr, "Taxa de Bia")
        d.digitar("4")
        conferir_botao_taxa(rr.textos(), True)
        clicar(rr, "Salvar taxa")
        aguardar(rr, "alterar o percentual de comissão")
        d.digitar("invalida")
        clicar(rr, "Liberar")
        aguardar(rr, "Senha do gerente errada.")
        assert d.banco(loja, consulta, "Bia") is None
        autorizar(rr, "alterar o percentual de comissão")
        aguardar(rr, "Percentual salvo")
        assert d.banco(loja, consulta, "Bia") == 400
        assert d.banco(loja, consulta, "Ana") is None
        # Se o aviso vencer durante a consulta, o vão descarta o clique enquanto se fecha.
        assert rr.dispensar_avisos(), "O aviso de salvamento não saiu"
        assert not d.tem_texto(rr.textos_para_clicar(), "Percentual salvo")
        # A barra de pílulas fica fixa sobre o início da área rolável.
        x, y = rr.ponto(400, 420)
        d.base.xdo("mousemove", str(x), str(y), "click", "--repeat", "12", "4")
        time.sleep(0.6)
        clicar(rr, "Ver outra pessoa")
        aguardar(rr, "Consultar a comissão de outra pessoa")
        rr.foto("-outra")
        d.base.xdo("key", "Escape")
        aguardar(rr, "Taxa de Bia")
        clicar(rr, "Ver outra pessoa")
        autorizar(rr, "Consultar a comissão de outra pessoa")
        aguardar(rr, "Voltar à minha")
        clicar(rr, "Ana")
        aguardar(rr, "Taxa de Ana")
        rr.foto("-autorizada")
        clicar(rr, "Voltar à minha")
        aguardar(rr, "Taxa de Bia")
        clicar(rr, "Ver outra pessoa")
        aguardar(rr, "Consultar a comissão de outra pessoa")
        d.base.xdo("key", "Escape")
        aguardar(rr, "Taxa de Bia")
        assert d.banco(loja, consulta, "Ana") is None
    d.tema.por_fora(loja, """
        INSERT INTO produto (id,codigo,nome,unidade,ativo,tipo,criado_em,atualizado_em,dispositivo,comissao)
        VALUES ('variacao-016','016TESTE','Luva de teste','UN',1,'produto',
                '2026-01-01T00:00:00Z','2026-01-01T00:00:00Z','teste',400);
    """)
    with tela("TelaPeca", {"produtoId":"variacao-016"}, "Ana", d.base.SENHA["Ana"]) as rr:
        # Mesmo na sessão da gerente, a revelação na ficha exige a senha no abismo.
        clicar(rr, "Mostrar valores")
        rr.autorizar_olho(lambda tx: d.tem_texto(tx, "Mostrar os dados protegidos")
                          and not any(s == "Custo" for _, _, s in tx))
        assert "Custo" in d.textos_limpos(aguardar(rr, "Custo"))
        clicar(rr,"Tamanho ou cor")
        aguardar(rr,"Este produto é")
        assert d.clicar_abaixo(rr,"Este produto é")
        d.digitar("P")
        # O aviso de rascunho move os campos do vão depois da primeira letra.
        d.base.xdo("key", "Tab")
        def na_variacao(t):
            return any(s == "Novo tamanho ou cor" and (x, y, "TESTE_ROTULO_COM_FOCO") in t for x, y, s in t)
        assert na_variacao(rr.esperar_vao(na_variacao))
        d.digitar("M")
        clicar(rr,"Conferir comissão")
        aguardar(rr,"Confirme a comissão de M.")
        time.sleep(0.6)
        rr.foto("-comissao")
        assert d.banco(loja,"SELECT COUNT(*) FROM produto WHERE grade<>''")==0
        d.base.xdo("key","Escape")
        aguardar(rr,"Descartar alterações?")
        rr.foto("-anotar")
        clicar(rr,"Anotar")
        aguardar(rr,"Anotado nos Rascunhos.")
        assert d.banco(loja,"SELECT COUNT(*) FROM trabalho WHERE tipo='peca' AND alvo_id='variacao-016'")==1
        assert d.banco(loja,"SELECT COUNT(*) FROM produto WHERE grade<>''")==0
    d.tema.por_fora(loja, """
        INSERT INTO produto (id,codigo,nome,unidade,ativo,tipo,criado_em,atualizado_em,dispositivo,variacao)
        VALUES ('peca-a','LU-123','Luva de teste','UN',1,'produto','2026-01-01','2026-01-01','A','P'),
               ('peca-b','lu123','Luva de teste','UN',1,'produto','2026-01-01','2026-01-01','B','M'),
               ('peca-c','B-700','Filtro de teste','UN',1,'produto','2026-01-01','2026-01-01','A',''),
               ('peca-d','B700','Filtro de teste','UN',1,'produto','2026-01-01','2026-01-01','B','');
    """)
    with tela("TelaDuplicatas", {}, "Bia", "caixa-teste") as rr:
        clicar(rr, "Conferir uma por vez")
        aguardar(rr, "Pular")
        time.sleep(0.7)
        rr.foto("-uma")
        textos = rr.textos()
        _, topo, _, altura = d.u.geos(textos)["luzGuia"]
        x,y = next((x,y) for x,y,t in textos if t == "Código B-700")
        assert topo <= y <= topo + altura, "Destaque fora da pendência"
        luz_no_cartao(os.path.join(fotos, "TelaDuplicatas-uma.png"),*rr.ponto(x,y))
        clicar(rr, "Pular")
        aguardar(rr, "Anterior")
        time.sleep(0.5)
        rr.foto("-segunda")
    with tela("TelaDuplicatas", {}, "Bia", "caixa-teste") as rr:
        aguardar(rr, "Anterior")
        clicar(rr, "Anterior")
        clicar(rr, "Ver lista")
        aguardar(rr, "Próximo código deste caixa")
        assert d.banco(loja,"SELECT COUNT(*) FROM produto_juncao")==0
        rr.foto("-lista")
    pessoa = criar_gerente(loja, fotos, logs)
    retirada_na_tela(loja, fotos, logs, pessoa)
    comissao_apos_retirada(loja, fotos, logs)
    erros = [e for caminho in logs for e in d.tema.erros_de_script(caminho)]
    assert not erros, erros[:3]
    print("Usuários, acesso, gravação de taxa, consulta de terceiros e rascunho de variação conferidos.")


if __name__ == "__main__":
    d.base.exigir_isolamento(d.TELA)
    with subprocess.Popen(tela_virtual.xvfb(d.TELA, "1920x1080x24"), stderr=subprocess.DEVNULL) as servidor:
        try:
            time.sleep(1)
            assert servidor.poll() is None
            executar()
        finally:
            servidor.terminate()
