#!/usr/bin/env python3
"""R19 / DP-18 (decisão do proprietário, 25/11/2026, regra 19): só o gerente desfaz a devolução de um cheque,
com registro.

Em Financeiro › Cheques › Todos, um cheque devolvido (depositado no "Banco R19", com a dívida lançada no Receber):
- a linha do cheque devolvido tem o botão "Desfazer";
- o clique pergunta "Desfazer a devolução do cheque?", diz que o cheque volta a ficar depositado no banco, que a
  saída da conta é estornada e que a dívida lançada no Receber, se houver, é cancelada;
- confirmado (a Ana é gerente), o cheque volta a "depositado", a saída da conta é estornada, a dívida é cancelada
  e o registro "cheque.desfazer_devolucao" fica no histórico.

O cheque, o banco, os dois movimentos e a dívida entram direto no banco da loja de teste, pelo núcleo (os gatilhos
da troca de dados usam as funções do Rustinho), antes de abrir. Usa o jeito de ler a tela de `telas_d09.py`.

    python3 app/testes/telas_r19_cheque.py [pasta para as fotos]
"""

import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09 as base  # noqa: E402
from telas_d09 import TELA, Rustinho, conferir, montar_loja  # noqa: E402
import tela_virtual  # noqa: E402

AGORA = "strftime('%Y-%m-%dT%H:%M:%SZ', 'now')"
PERGUNTA = "Desfazer a devolução do cheque?"


def ler(pasta, sql):
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    try:
        return c.execute(sql).fetchone()
    finally:
        c.close()


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="fotos-r19-")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-r19-")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    tudo_certo = True
    try:
        montar_loja(pasta)
        ana = ler(pasta, "SELECT id FROM usuario WHERE nome = 'Ana'")[0]
        cliente = ler(pasta, "SELECT id FROM pessoa WHERE nome LIKE 'Zé%' ORDER BY rowid LIMIT 1")
        if not cliente:
            raise RuntimeError("a loja de teste não tem o cliente Zé")
        ze = cliente[0]
        base._aux_nucleo.executar("estavel", "executar_por_fora", {"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_SQL": (
            "INSERT INTO conta_loja (id, nome, tipo, saldo_inicial, ativo, ordem, criado_em, atualizado_em)"
            f" VALUES ('cl-r19', 'Banco R19', 'banco', 0, 1, 9, {AGORA}, {AGORA});"
            "INSERT INTO cheque (id, cliente_id, emitente, banco, numero, valor, bom_para, situacao, situacao_em,"
            " situacao_por, conta_loja_id, observacoes, criado_em, criado_por, dispositivo, retorno_carteira)"
            f" VALUES ('ch-r19', '{ze}', 'Emitente R19', 'Itaú', '000777', 25000, date('now'), 'devolvido', {AGORA},"
            f" '{ana}', 'cl-r19', 'Devolvido: Sem fundos', {AGORA}, '{ana}', 'disp-r19', 'ch-r19');"
            "INSERT INTO movimento_conta (id, conta_id, data, valor, tipo, descricao, origem_id, usuario_id, criado_em,"
            " dispositivo) VALUES"
            f" ('mv-r19-dep', 'cl-r19', date('now'), 25000, 'deposito_cheque', 'Depósito do cheque nº 000777',"
            f" 'ch-r19', '{ana}', {AGORA}, 'disp-r19'),"
            f" ('mv-r19-dev', 'cl-r19', date('now'), -25000, 'cheque_devolvido',"
            f" 'Cheque nº 000777 devolvido · Sem fundos', 'ch-r19', '{ana}', {AGORA}, 'disp-r19');"
            "INSERT INTO conta_loja (id,nome,tipo,saldo_inicial,ativo,ordem,criado_em,atualizado_em)"
            f" VALUES ('cl-tro03','Banco Azul','banco',0,1,10,{AGORA},{AGORA});"
            "INSERT INTO cheque (id,cliente_id,numero,valor,bom_para,situacao,situacao_em,situacao_por,"
            " conta_loja_id,criado_em,criado_por,dispositivo)"
            f" VALUES ('ch-tro03','{ze}','000778',9000,date('now'),'depositado',{AGORA},'{ana}',"
            f" 'cl-tro03',{AGORA},'{ana}','disp-a');"
            "INSERT INTO movimento_conta (id,conta_id,data,valor,tipo,origem_id,usuario_id,criado_em,dispositivo)"
            f" VALUES ('dep-a','cl-r19',date('now'),9000,'deposito_cheque','ch-tro03','{ana}',{AGORA},'disp-a'),"
            f" ('dep-b','cl-tro03',date('now'),9000,'deposito_cheque','ch-tro03','{ana}',{AGORA},'disp-b');"
            "INSERT INTO cheque (id,cliente_id,numero,valor,bom_para,situacao,situacao_em,situacao_por,"
            " criado_em,criado_por,dispositivo)"
            f" VALUES ('ch-carteira','{ze}','000779',7000,date('now'),'carteira',{AGORA},'{ana}',"
            f" {AGORA},'{ana}','disp-a');"
            "INSERT INTO movimento_conta (id,conta_id,data,valor,tipo,origem_id,usuario_id,criado_em,dispositivo)"
            f" VALUES ('dep-c','cl-tro03',date('now'),7000,'deposito_cheque','ch-carteira','{ana}',{AGORA},'disp-b');"
            # No primeiro ciclo, retorno_carteira é o id do cheque. Só a dívida desse ciclo é desfeita.
            "INSERT INTO conta_receber (id, cliente_id, parcela, parcelas, descricao, valor, vencimento, criado_em,"
            f" criado_por, dispositivo) VALUES ('cheque:ch-r19:ch-r19:1', '{ze}', 1, 1, 'Cheque nº 000777 devolvido', 25000,"
            f" date('now'), {AGORA}, '{ana}', 'disp-r19');"
        )}, raiz=base.RAIZ)
        r = Rustinho(pasta, "TelaFinanceiro", {"secao": "cheques"}, fotos, "r19-cheque")
        try:
            r.entrar("Ana")
            time.sleep(2.5)
            if not r.clicar("Todos"):
                raise RuntimeError(f"não achei o filtro Todos (veja {r.saida})")
            time.sleep(1.5)
            if not r.clicar("Nº 000777", comeca=True):
                raise RuntimeError(f"não achei a linha do cheque devolvido (veja {r.saida})")
            time.sleep(1.0)
            tx = r.textos()
            tudo_certo &= conferir("cheque devolvido: a linha tem o botão Desfazer", r.foto("-1"), tx,
                                   igual=["Desfazer"])
            if not r.clicar("Desfazer"):
                raise RuntimeError(f"não achei o botão Desfazer na linha do cheque devolvido (veja {r.saida})")
            time.sleep(1.2)
            tudo_certo &= conferir(
                "a pergunta diz o que volta: depositado no banco, a saída estornada e a dívida (se houver) cancelada",
                r.foto("-2"), r.textos(),
                tem=[PERGUNTA, "volta a ficar depositado em Banco R19, e a saída da conta é estornada.",
                     "Se a devolução lançou uma dívida no Receber, ela é cancelada. Só o gerente pode."],
                igual=["Desfazer a devolução"])
            if not r.clicar("Desfazer a devolução"):
                raise RuntimeError(f"não achei o botão Desfazer a devolução (veja {r.saida})")
            fim = time.time() + 8
            while time.time() < fim and ler(pasta, "SELECT situacao FROM cheque WHERE id = 'ch-r19'")[0] != "depositado":
                time.sleep(0.3)
            situacao = ler(pasta, "SELECT situacao FROM cheque WHERE id = 'ch-r19'")[0]
            estorno = ler(pasta, "SELECT estornado_em IS NOT NULL FROM movimento_conta WHERE id = 'mv-r19-dev'")[0]
            divida = ler(pasta, "SELECT cancelado_em IS NOT NULL FROM conta_receber WHERE id = 'cheque:ch-r19:ch-r19:1'")[0]
            registro = ler(pasta, "SELECT COUNT(*) FROM auditoria WHERE acao = 'cheque.desfazer_devolucao'"
                                  " AND entidade_id = 'ch-r19'")[0]
            ok = situacao == "depositado" and estorno == 1 and divida == 1 and registro == 1
            print(("✔" if ok else "✘") + " confirmado: o cheque volta a depositado, a saída é estornada, a dívida sai"
                  f" e fica o registro (situação={situacao} estorno={estorno} dívida cancelada={divida}"
                  f" registro={registro}; foto: {r.foto('-3')})", flush=True)
            tudo_certo &= ok
            def tocar(rotulo, prefixo=False):
                fim = time.monotonic() + 5
                while time.monotonic() < fim:
                    if r.clicar(rotulo, comeca=prefixo):
                        time.sleep(0.65)
                        return
                    time.sleep(0.15)
                r.foto("-tro03-falha")
                raise RuntimeError(f"Não encontrei {rotulo} na conferência do cheque")

            tocar("Nº 000778", True)
            tocar("Devolvido")
            tudo_certo &= conferir("conferir os depósitos antes da devolução bancária",
                                   r.foto("-tro03-1"), r.textos(),
                                   tem=["Conferir o cheque nº 000778", "Depósito em Banco Azul", "Depósito em Banco R19"])
            if not r.clicar_seta_de_cima():
                raise RuntimeError("Não consegui voltar da conferência")
            time.sleep(0.7)
            # A primeira linha também pode mostrar Desfazer. Usar o da linha do 000778.
            onde = next(((x, y) for x, y, t in r.textos_para_clicar() if t.startswith("Nº 000778")), None)
            if onde is None:
                raise RuntimeError("não achei a linha do cheque 000778 depois de voltar")
            base.xdo("mousemove", str(onde[0]), str(onde[1]))
            time.sleep(0.5)
            t = r.textos_para_clicar()
            y = next(y for _, y, s in t if s.startswith("Nº 000778"))
            botao = next(((a, b) for a, b, s in t if s == "Desfazer" and abs(b - y) < 20), None)
            if not botao:
                raise RuntimeError("Não achei Desfazer na linha do cheque 000778")
            base.xdo("mousemove", str(botao[0]), str(botao[1]), "click", "1")
            def conferindo(t):
                return any(s.startswith("Conferir o cheque nº 000778") for _, _, s in t)
            if not conferindo(r.esperar_vao(conferindo)):
                raise RuntimeError("Não abriu a conferência do cheque 000778")
            tocar("Depósito em Banco R19")
            tudo_certo &= conferir("escolher o depósito sem estornar antes de confirmar",
                                   r.foto("-tro03-2"), r.textos(), tem=["Manter este uso", "Estornar este uso"])
            busca = ("SELECT group_concat(id, ',') FROM (SELECT id FROM movimento_conta "
                     "WHERE origem_id='ch-tro03' AND estornado_em IS NULL ORDER BY id)")
            if ler(pasta, busca) != ("dep-a,dep-b",):
                raise RuntimeError("O saldo mudou antes da confirmação")
            tocar("Confirmar estorno")
            fim = time.monotonic() + 6
            while time.monotonic() < fim and ler(pasta, busca) != ("dep-a",):
                time.sleep(0.15)
            r.foto("-tro03-3")
            if (ler(pasta, busca) != ("dep-a",) or
                    ler(pasta, "SELECT situacao,conta_loja_id FROM cheque WHERE id='ch-tro03'") != ("depositado","cl-r19")):
                raise RuntimeError("O depósito escolhido não foi mantido sozinho")
            print("TRO-03 conferido na tela e no saldo dos dois bancos de teste.", flush=True)
            tocar("Nº 000779", True)
            tocar("Depositar")
            tudo_certo &= conferir("a carteira e o depósito conhecido precisam da escolha do gerente",
                                   r.foto("-carteira-1"), r.textos(),
                                   tem=["Conferir o cheque nº 000779", "Depósito em Banco Azul", "Em carteira"])
            # O resumo e o filtro usam a mesma frase, antes do título do diálogo.
            textos = r.textos_para_clicar()
            titulo = next(i for i, (_, _, t) in enumerate(textos) if t.startswith("Conferir o cheque nº 000779"))
            opcoes = {(x, y) for x, y, t in textos[titulo + 1:] if t == "Em carteira"}
            if len(opcoes) != 1:
                raise RuntimeError("Não achei uma única opção Em carteira dentro da conferência")
            x, y = next(iter(opcoes))
            base.xdo("mousemove", str(x), str(y), "click", "1")
            time.sleep(0.65)
            saldo = ("SELECT COUNT(*) FROM movimento_conta WHERE origem_id='ch-carteira' "
                     "AND tipo='deposito_cheque' AND estornado_em IS NULL")
            if ler(pasta, saldo) != (1,):
                raise RuntimeError("A escolha mudou o saldo antes da confirmação")
            tudo_certo &= conferir("deixar na carteira e estornar o depósito",
                                   r.foto("-carteira-2"), r.textos(),
                                   tem=["Deixar em carteira", "Estornar este uso"])
            tocar("Confirmar estorno")
            fim = time.monotonic() + 6
            while time.monotonic() < fim and ler(pasta, saldo) != (0,):
                time.sleep(0.15)
            r.foto("-carteira-3")
            if (ler(pasta, saldo) != (0,) or
                    ler(pasta, "SELECT situacao,conta_loja_id FROM cheque WHERE id='ch-carteira'") != ("carteira", None)):
                raise RuntimeError("O cheque em carteira ainda tem depósito ativo")
            print("TRO-03 conferido em carteira, sem depósito pendente.", flush=True)
        finally:
            r.fechar()
    finally:
        xvfb.terminate()
        shutil.rmtree(pasta, ignore_errors=True)
    print("RESULTADO:", "tudo certo" if tudo_certo else "HÁ FALHA")
    return 0 if tudo_certo else 1


if __name__ == "__main__":
    sys.exit(main())
