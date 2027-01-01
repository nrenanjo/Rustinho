#!/usr/bin/env python3
"""T120, comparar digitação e chegada dos blocos. Rodar sozinho no build-de-teste.

  RUSTINHO_BIN_ESTAVEL=... RUSTINHO_PROGRAMA=... python3 telas_busca_inicio_t120.py --preparar lista_continua_20000_... lojas
  RUSTINHO_PROGRAMA=... python3 telas_busca_inicio_t120.py lojas resultado

Reutilizar as mesmas lojas a cada rodada. Tanto a preparação quanto as
medições operam em cópias. A tela, as duas sequências e os tempos são os
de telas_busca_rapida. O tempo do quadro inclui a espera pela apresentação.
"""

import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
from contextlib import closing

os.environ.setdefault("RUSTINHO_TELA", ":74")
os.environ["QSG_RENDER_LOOP"] = "basic"
sys.path.insert(0, str(Path(__file__).resolve().parent))
import telas_busca_rapida as h  # noqa: E402
import telas_beta_t022_gerentes as contas  # noqa: E402

PERFIS = ("restrito", "financeiro")
QUANTIDADE = 100
TABELAS = ("produto", "pessoa", "ordem_servico", "compra", "encomenda", "conta_receber",
           "conta_pagar", "cheque", "devolucao", "venda", "trabalho")


def ler(loja):
    return closing(sqlite3.connect((loja / "rustinho.db").resolve().as_uri() + "?mode=ro", uri=True))


def sha(loja):
    # A janela de teste encerra sem apagar a lembrança de busca. Pode
    # restar um WAL com os dados mais recentes da preparação.
    hashes = {}
    for nome in ("rustinho.db", "rustinho.db-wal"):
        if (loja / nome).is_file():
            with (loja / nome).open("rb") as f:
                hashes[nome] = hashlib.file_digest(f, "sha256").hexdigest()
    return hashes


def preencher(loja):
    # Somente registros fictícios nas tabelas consultadas, sem nota ou XML.
    # Mesmo prefixo das peças para haver resultados em todos os blocos.
    estado = '{"observacoes":"Pastilha lista 1111"}'
    resumo = hashlib.sha256(estado.encode()).hexdigest()
    h.tema.por_fora(str(loja), f"""
        BEGIN;
        CREATE TEMP TABLE massa AS
        WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<{QUANTIDADE})
        SELECT i,'T120-'||i AS k,'Pastilha lista '||(111100+i) AS nome,
               '2026-12-18T10:00:00Z' AS dt,'2027-01-15' AS vence,
               (SELECT valor FROM config WHERE chave='dispositivo_id') AS disp,
               (SELECT id FROM usuario WHERE nome='Bia') AS uid,
               (SELECT id FROM produto WHERE nome='PASTILHA LISTA 11116') AS peca
        FROM n;
        INSERT INTO pessoa(id,codigo,cliente,fornecedor,nome,busca,criado_em,atualizado_em,dispositivo)
            SELECT k,k,1,1,nome,lower(nome),dt,dt,disp FROM massa;
        INSERT INTO ordem_servico(id,numero,dispositivo,caixa_nome,cliente_id,cliente_nome,criado_em,atualizado_em)
            SELECT k,i,disp,'Caixa 1',k,nome,dt,dt FROM massa;
        INSERT INTO compra(id,fornecedor_id,numero,criado_em,criado_por,dispositivo)
            SELECT k,k,i,dt,uid,disp FROM massa;
        INSERT INTO venda(id,tipo,numero,dispositivo,caixa_nome,situacao,cliente_id,cliente_nome,
                          vendedor_id,subtotal,total,criado_em)
            SELECT 'v'||k,'venda',i,disp,'Caixa 1','concluida',k,nome,uid,1000,1000,dt FROM massa
            UNION ALL
            SELECT 'o'||k,'orcamento',i,disp,'Caixa 1','aberto',k,nome,uid,1000,1000,dt FROM massa;
        INSERT INTO venda_item(id,venda_id,ordem,produto_id,descricao,quantidade,preco,total)
            SELECT id,id,1,peca,m.nome,1000,1000,1000 FROM venda v JOIN massa m ON m.k=v.cliente_id;
        INSERT INTO devolucao(id,numero,dispositivo,caixa_nome,venda_id,cliente_id,cliente_nome,
                              valor,dinheiro,usuario_id,criado_em)
            SELECT k,i,disp,'Caixa 1','v'||k,k,nome,1000,1000,uid,dt FROM massa;
        INSERT INTO devolucao_item(id,devolucao_id,venda_item_id,produto_id,descricao,quantidade,valor_item,valor)
            SELECT k,k,'v'||k,peca,nome,1000,1000,1000 FROM massa;
        INSERT INTO encomenda(id,numero,cliente_id,cliente_nome,descricao,quantidade,criado_em,atualizado_em,dispositivo)
            SELECT k,i,k,nome,nome,1000,dt,dt,disp FROM massa;
        INSERT INTO conta_pagar(id,fornecedor_id,descricao,valor,vencimento,criado_em,criado_por,dispositivo)
            SELECT k,k,nome,1000,vence,dt,uid,disp FROM massa;
        INSERT INTO conta_receber(id,cliente_id,descricao,valor,vencimento,criado_em,criado_por,dispositivo)
            SELECT k,k,nome,1000,vence,dt,uid,disp FROM massa;
        INSERT INTO cheque(id,cliente_id,emitente,numero,valor,bom_para,criado_em,criado_por,dispositivo)
            SELECT k,k,nome,i,1000,vence,dt,uid,disp FROM massa;
        INSERT INTO trabalho(id,usuario_id,dispositivo_origem,tipo,alvo_id,titulo,estado_json,resumo_sha256,
                             criado_em,atualizado_em,atualizado_ms,anotado)
            SELECT k,uid,disp,'venda',k,nome,'{estado}','{resumo}',dt,dt,unixepoch(dt)*1000+i,1 FROM massa;
        COMMIT;
    """)


def liberar_financeiro(loja, saida):
    # A permissão da loja precisa da assinatura normal da Ana. Não basta
    # mudar uma chave no banco. Medir apenas depois de conferir como Bia.
    r = h.u.Rustinho(str(loja), "TelaConfiguracoes", {"secao": "gerente"}, str(saida), "liberar")
    try:
        r.redimensionar(1920, 1080)
        r.entrar("Ana")
        texto = "Financeiro: contas a pagar, contas da loja, cheques e comissões"
        contas.d.esperar(r, lambda t: contas.tem_exato(t, texto))
        if not contas.t19.clicar_visivel(r, texto) or not r.clicar("Salvar"):
            raise RuntimeError("Não foi possível mudar Financeiro na aba Gerente")
        t = r.esperar_vao(lambda tx: contas.d.tem_texto(tx, contas.CONFIRMAR_ACAO))
        if not contas.d.tem_texto(t, contas.CONFIRMAR_ACAO):
            raise RuntimeError("Faltou o pedido de confirmação da Ana")
        if not contas.d.clicar_abaixo(r, "Senha do gerente", 40):
            raise RuntimeError("O campo de confirmação não apareceu")
        contas.d.digitar(h.base.SENHA["Ana"])
        h.base.xdo("key", "Return")
        t = contas.d.esperar(r, lambda tx: contas.tem_exato(tx, "Salvo."))
        if not contas.tem_exato(t, "Salvo."):
            raise RuntimeError("Financeiro não foi salvo")
    finally:
        r.fechar()


def preparar(origem, saida):
    if not re.fullmatch(r"lista_continua_20000_[0-9a-f]{16}", origem.name):
        raise ValueError("Use a loja fictícia de montar_lista_continua com 20 mil peças")
    if not os.access(os.environ.get("RUSTINHO_BIN_ESTAVEL", ""), os.X_OK):
        raise RuntimeError("Informe o binário estavel já compilado em RUSTINHO_BIN_ESTAVEL")
    restrita, livre = (saida / p for p in PERFIS)
    shutil.copytree(origem, restrita)
    with ler(restrita) as db:
        sql = "SELECT count(*), count(*) FILTER (WHERE nome LIKE '% lista _____') FROM produto"
        if db.execute(sql).fetchone() != (20000, 20000):
            raise ValueError("A loja não contém as 20 mil peças de teste")
    ok, detalhe = contas.criar_pela_ficha(str(restrita), str(saida), [], "Bia", h.base.SENHA["Bia"], False)
    if not ok:
        raise RuntimeError(detalhe)
    preencher(restrita)
    shutil.copytree(restrita, livre)
    liberar_financeiro(livre, saida)
    manifesto = {}
    for perfil in PERFIS:
        loja = saida / perfil
        with ler(loja) as db:
            totais = {t: db.execute(f"SELECT count(*) FROM {t}").fetchone()[0] for t in TABELAS}
            if totais["produto"] != 20000 or min(totais.values()) < QUANTIDADE or totais["venda"] < 2 * QUANTIDADE:
                raise RuntimeError(f"Faltaram listas em {perfil}: {totais}")
        manifesto[perfil] = {"sha256": sha(loja), "quantidades": totais}
    (saida / "lojas.json").write_text(json.dumps(manifesto, indent=2))
    print(manifesto, flush=True)


def digitar():
    # Nada de r.textos(), fotos ou consultas ao banco neste intervalo.
    inicio = time.time_ns() // 1_000_000
    h.teclar(h.TEXTO_A, 20)
    h.teclar("BackSpace", 20, tecla=True, vezes=h.APAGAR_A)
    h.teclar(h.FIM_A, 20)
    time.sleep(0.4)
    h.base.xdo("key", "ctrl+a")
    h.base.xdo("key", "BackSpace")
    time.sleep(0.4)
    h.teclar(h.TEXTO_B, 220)
    time.sleep(5)
    return inicio, time.time_ns() // 1_000_000


def edicoes_esperadas():
    def prefixos(s):
        return [s[:i+1] for i in range(len(s))]
    apagadas = [h.TEXTO_A[:-i] for i in range(1, h.APAGAR_A + 1)]
    return prefixos(h.TEXTO_A) + apagadas + [apagadas[-1] + f for f in prefixos(h.FIM_A)] + [""] + prefixos(h.TEXTO_B)


def conferir(log, perfil, inicio, fim, salvo, blocos_obrigatorios=False):
    texto = Path(log).read_text(errors="replace")
    eventos = [json.loads(l.split("T120@", 1)[1]) for l in texto.splitlines() if "T120@" in l]
    edicoes = [e for e in eventos if e[0] == "edicao"]
    quadros = [e for e in eventos if e[0] == "quadro"]
    # A janela registra o maior intervalo de cada dez pulsos. Incluir também
    # o grupo que contém o fim, pois a janela pode ainda estar parada no corte.
    pulsos = []
    for evento in eventos:
        if evento[0] == "pulso" and evento[1] >= inicio:
            pulsos.append(evento)
            if evento[1] >= fim:
                break
    acessos = [e[1] for e in eventos if e[0] == "financeiro"]
    esperado = edicoes_esperadas()
    ordem = [(e[1], e[4]) for e in edicoes] == list(enumerate(esperado, 1))
    anterior = 0
    tempos = []
    # Várias edições podem aparecer juntas no primeiro quadro que as contém.
    # Cobrar a espera de cada tecla até esse quadro, inclusive a mais antiga.
    sincronizados = True
    for _, n, ms, visivel in quadros:
        if (not anterior < n <= len(edicoes) or visivel != edicoes[n-1][4]
                or not edicoes[n-1][3] <= ms <= fim):
            sincronizados = False
            break
        tempos.extend(ms - e[2] for e in edicoes[anterior:n])
        anterior = n
    pausa = max((e[2] for e in pulsos), default=None)
    gravou, resumo = h.conferir_gravacoes(log, inicio, fim)
    regras = {
        "perfil": bool(acessos) and all(v is (perfil != "restrito") for v in acessos),
        "ordem": ordem and all(inicio <= e[2] <= e[3] <= fim for e in edicoes),
        "quadros": sincronizados and anterior == len(esperado) and min(tempos, default=-1) >= 0,
        "pausas": bool(pulsos) and pulsos[-1][1] >= fim and pausa <= h.PAUSA_MAXIMA_MS
                  and (not edicoes or edicoes[0][2] - inicio <= h.PAUSA_MAXIMA_MS),
        "disco": gravou and salvo == h.TEXTO_FINAL,
        "qml": not re.search(r"TypeError|ReferenceError", texto),
    }
    blocos = {}
    if blocos_obrigatorios:
        listas = set("pecas oficina compras fornecedores".split())
        if perfil != "restrito":
            listas.update(("pagar", "cheques"))
        if perfil == "todas":
            listas.update("clientes orcamentos vendas encomendas receber devolucoes rascunhos".split())
        for e in eventos:
            if e[0] == "bloco" and e[1] == len(esperado) and edicoes:
                blocos.setdefault(e[3], {"ms":e[2] - edicoes[-1][2], "itens":e[4]})
        regras["listas"] = set(blocos) == listas and all(0 <= x["ms"] <= fim - edicoes[-1][2] for x in blocos.values())
        efetivas = [e[3] for e in eventos if e[0] == "listas" and e[2]]
        regras["padrao"] = bool(efetivas) and set(efetivas[-1]) == listas and efetivas[-1][:4] == [
            "pecas", "oficina", "compras", "fornecedores"]
    return {"perfil": perfil, "regras": regras, "edicoes": len(edicoes), "quadros": len(quadros),
            "tecla_ate_quadro_ms": tempos, "maior_ms": max(tempos, default=None),
            "p95_ms": sorted(tempos)[math.ceil(.95 * len(tempos))-1] if tempos else None,
            "maior_pausa_ms": pausa, "gravacoes": resumo, "blocos": blocos}


class Janela(h.u.Rustinho):
    # A abertura de telas_tema_0918 repassa RUSTINHO_ARGS_TESTE. Os pontos
    # de clique de telas_unidades já consideram a posição da janela no Xvfb.
    __init__ = h.tema.Rustinho.__init__


def medir(origem, saida, perfil, manifesto):
    os.environ["RUSTINHO_ARGS_TESTE"] = "--medir-toque --diagnostico-lista=inicio-t120"
    if perfil == "todas":
        os.environ["RUSTINHO_ARGS_TESTE"] += "-todas"
    with tempfile.TemporaryDirectory(prefix="t120-") as pasta:
        loja = Path(pasta) / perfil
        shutil.copytree(origem / ("financeiro" if perfil == "todas" else perfil), loja)
        if sha(loja) != manifesto["sha256"]:
            raise RuntimeError("Loja de teste diferente da base")
        # Ao entrar, a janela já abre o Início. --abrir TelaInicio empilha um
        # segundo Início e duplica o tratamento dos avisos e a chave de busca.
        r = Janela(str(loja), "", {}, str(saida), perfil)
        try:
            h.tela_virtual.xdotool(["search", "--sync", "--onlyvisible", "--class", "rustinho"],
                                   env=dict(os.environ, DISPLAY=h.TELA), check=True, timeout=60)
            r.redimensionar(1920, 1080)
            r.entrar("Bia")
            t = h.esperar_tela(r, "Abrindo o Início", lambda tx: "buscaDaInicio" in h.u.geos(tx))
            r.clicar_em(h.u.geos(t)["buscaDaInicio"])
            time.sleep(.5)
            r.textos()  # Confere o acesso real e o foco antes de medir.
            time.sleep(.5)
            inicio, fim = digitar()
            time.sleep(.5)  # Aguarda o registro do grupo de pulsos que cruza o corte.
            if r.p.poll() is not None:
                raise RuntimeError(f"O Rustinho fechou durante o ensaio em {perfil}")
            with ler(loja) as db:
                linha = db.execute("""SELECT estado_json FROM lembranca_tela l JOIN usuario u ON u.id=l.usuario_id
                                      WHERE u.nome='Bia' AND l.tela='busca/TelaInicio'""").fetchone()
                estado = json.loads(linha[0]) if linha else {}
                if estado.get("sobrepostas"):
                    raise AssertionError("O ensaio abriu mais de um Início")
                salvo = estado.get("textos", {}).get("inicio/")
                if salvo != h.TEXTO_FINAL:
                    raise AssertionError(f"Loja sintética, última edição divergente: {estado!r}")
        finally:
            r.fechar()
    return dict(conferir(r.saida, perfil, inicio, fim, salvo, True), **manifesto)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--preparar", action="store_true")
    parser.add_argument("origem", type=Path)
    parser.add_argument("saida", type=Path)
    args = parser.parse_args()
    args.saida.mkdir(parents=True)
    xvfb = subprocess.Popen(h.tela_virtual.xvfb(h.TELA, "1920x1080x24"))
    try:
        time.sleep(1)
        if xvfb.poll() is not None:
            raise RuntimeError(f"Xvfb não abriu na tela {h.TELA}")
        if args.preparar:
            preparar(args.origem, args.saida)
            return
        manifesto = json.loads((args.origem / "lojas.json").read_text())
        resultados = []
        for perfil in (*PERFIS, "todas"):
            resumo = medir(args.origem, args.saida, perfil, manifesto["financeiro" if perfil == "todas" else perfil])
            resultados.append(resumo)
            print(json.dumps(resumo, ensure_ascii=False), flush=True)
            (args.saida / "resultado.json").write_text(json.dumps(resultados, ensure_ascii=False, indent=2))
        if not all(all(r["regras"].values()) for r in resultados):
            raise SystemExit(1)
    finally:
        xvfb.terminate()
        xvfb.wait(timeout=10)


if __name__ == "__main__":
    main()
