#!/usr/bin/env python3
"""0.9.19 Beta, fase A (010, T018; desenho A §8.2 e §8.4, B-8): o gerente da Beta não é desativado nem rebaixado pelas
telas de cadastro.

- T1: na ficha da própria gerente (Usuários), a nota "Para deixar de ser gerente ou sair da loja…" (017) aparece
  antes de qualquer clique; clicar em "Ativo" e salvar mostra "Usuário alterado." (o "Ativo" está travado, então nada
  foi desmarcado), sem a recusa do núcleo; a linha continua ativa, gerente e com o marcador.
- T2: no mapa "Quem é gerente" (Configurações), a nota "Quem tem conta de gerente não sai do cargo por aqui…" aparece;
  clicar no nome da gerente e salvar não mostra a recusa do núcleo ("…o cargo não muda por este cadastro."); a linha continua
  gerente.
- T3: zero TypeError/ReferenceError nos registros.
- T5 (parecer 77, B-8): no usuário novo, desmarcar "Ativo" e marcar "Tornar gerente" volta a marcar "Ativo"; a Bia é
  criada gerente e ativa, sem a recusa do núcleo ("Um gerente fica sempre ativo").
- T4: na ficha da própria gerente, os campos de senha não aparecem (o núcleo recusa a troca por ali) e a nota diz
  onde trocar ("Minha senha", na aba Loja das Configurações).

Com as telas de antes da T018 (sem as notas e com os controles soltos), T1 e T2 reprovam: a nota não existe, e o
clique desmarca, o que o núcleo recusa.

Uso: python3 telas_beta_t018_travado.py [pasta das fotos]. Precisa de Xvfb, xdotool e ImageMagick; o programa vem de
RUSTINHO_PROGRAMA. Rodar sempre isolado da rede (o executor confinado, ou o rodar_isolado.sh). Sai com 0 se aprovado.
"""

import os
import shutil
import subprocess
import sys
import tempfile
import time

os.environ.setdefault("RUSTINHO_TELA", ":82")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import telas_beta_t009 as t9  # noqa: E402  (a espera da linha-raiz)
import telas_dev2_protocolo4 as d  # noqa: E402  (os auxiliares do roteiro da Beta e a loja criada pela tela)
import telas_beta_t021_textos as t21  # noqa: E402  (o clique pelo lugar do item na janela)
import tela_virtual  # noqa: E402

u, tema = d.u, d.tema
TELA = u.TELA
MARCADOR = "!conta-de-gerente"
# 017 (T011): as notas levam a "Minha conta", onde o próprio gerente sai.
NOTA_FICHA = "Para deixar de ser gerente ou sair da loja, use 'Minha conta' em Configurações, na aba Loja."
NOTA_MAPA = "Quem tem conta de gerente não sai do cargo por aqui"
RECUSA_MAPA = "o cargo não muda por este cadastro"
NOTA_SENHA = "Para trocar a sua senha, use 'Minha senha' em Configurações, na aba Loja."


def linha_da_ana(loja):
    """(ativo, gerente, senha_hash é o marcador) da Ana."""
    ativo = d.banco(loja, "SELECT ativo FROM usuario WHERE nome = 'Ana'")
    gerente = d.banco(loja, "SELECT gerente FROM usuario WHERE nome = 'Ana'")
    marcador = d.banco(loja, "SELECT senha_hash = ? FROM usuario WHERE nome = 'Ana'", MARCADOR)
    return ativo, gerente, marcador


def vezes(textos, trecho):
    return sum(1 for t in d.textos_limpos(textos) if u.base.simples(trecho) in u.base.simples(t))


def clicar_abaixo_de(rr, texto, titulo, comeca=False):
    """Clica no `texto` que fica abaixo do `titulo` (o nome no mapa, não o do cabeçalho). Com `comeca`, vale o texto
    que começa com `texto` (na lista de Usuários, a própria pessoa aparece como "Ana  (você)")."""
    t = rr.textos()
    topo = [y for _, y, x in t if u.base.simples(x) == u.base.simples(titulo)]
    if not topo:
        return False
    alvo = u.base.simples(texto)
    achados = [(x, y) for x, y, s in t
               if (u.base.simples(s) == alvo or (comeca and u.base.simples(s).startswith(alvo))) and y > topo[0]]
    if not achados:
        return False
    px, py = rr.ponto(*achados[0])
    u.base.xdo("mousemove", str(px), str(py), "click", "1")
    return True


def ficha_travada(loja, fotos, logs, conferir):
    rr = u.Rustinho(loja, "TelaUsuarios", {}, fotos, "t018_ficha")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Ana"), 30)
        abriu = clicar_abaixo_de(rr, "Ana", "Usuários", comeca=True)
        d.esperar(rr, lambda x: d.tem_texto(x, "Alterar nome"), 15)
        abriu = abriu and rr.clicar("Alterar nome")
        t = d.esperar(rr, lambda x: d.tem_texto(x, NOTA_FICHA), 15)
        rr.foto("-1-ficha")
        nota = vezes(t, NOTA_FICHA)
        # A senha de um gerente não se troca por aqui: os campos saem e a nota diz onde trocar.
        nota_senha = d.tem_texto(t, NOTA_SENHA)
        sem_campo = not d.tem_texto(t, "Nova senha") and not d.tem_texto(t, "Trocar a senha")
        conferir("T4", "a ficha da gerente não mostra os campos de senha e diz onde trocar",
                 nota_senha and sem_campo, f"a nota da senha {nota_senha}; sem os campos {sem_campo}")
        clicou = d.trazer_a_vista(rr, "Ativo (pode entrar no Rustinho)") and rr.clicar("Ativo (pode entrar no Rustinho)")
        time.sleep(0.5)
        salvou = d.trazer_a_vista(rr, "Salvar") and rr.clicar("Salvar")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Usuário alterado."), 15)
        rr.foto("-2-salvo")
        alterado = d.tem_texto(t, "Usuário alterado.")
        depois = vezes(t, NOTA_FICHA)
        linha = linha_da_ana(loja)
        conferir("T1", "a ficha da gerente mostra a nota, o 'Ativo' não desmarca e salvar não é recusado",
                 abriu and nota == 1 and clicou and salvou and alterado and depois <= 1 and linha == (1, 1, 1),
                 f"abriu {abriu}; a nota {nota}× antes e {depois}× depois; clicou no Ativo {clicou}; salvou {salvou}; "
                 f"'Usuário alterado.' {alterado}; (ativo, gerente, marcador) {linha}")
    finally:
        rr.fechar()


def gerente_novo_ativo(loja, fotos, logs, conferir):
    """T5 (parecer 77, B-8): no formulário de usuário novo, desmarcar "Ativo" e depois marcar "Tornar gerente" marca
    "Ativo" de novo; a Bia é criada gerente e ativa (sem isso, o núcleo recusaria o gerente inativo)."""
    rr = u.Rustinho(loja, "TelaUsuarios", {"comecarNovo": True}, fotos, "t018_novo")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Como aparece na tela de entrada"), 30)
        passos = []
        passos.append(rr.clicar("Como aparece na tela de entrada"))
        d.digitar("Bia")
        passos.append(rr.clicar("Ativo (pode entrar no Rustinho)"))
        time.sleep(0.3)
        passos.append(rr.clicar("Tornar gerente"))
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Senha de um gerente (para confirmar)"), 10)
        passos.append(d.trazer_a_vista(rr, "Senha de gerente (pelo menos 4 caracteres)")
                      and rr.clicar("Senha de gerente (pelo menos 4 caracteres)"))
        d.digitar("bia-gerente-26")
        passos.append(rr.clicar("Repita a senha"))
        d.digitar("bia-gerente-26")
        # Parecer 81, B-4: o campo de confirmação fica inteiro na parte que rola, e o "Salvar" no pé da ficha, à vista:
        # o roteiro clica nos dois, como quem usa o mouse.
        passos.append(t21.clicar_no_meio(rr, "senhaDoGerenteQuePromoveCaixa"))
        d.digitar(d.base.SENHA["Ana"])
        rr.foto("-1-preenchido")
        passos.append(rr.clicar("Salvar"))
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Usuário criado."), 30)
        rr.foto("-2-salvo")
        criado = d.tem_texto(t, "Usuário criado.")
        linha = None
        try:
            linha = (d.banco(loja, "SELECT gerente FROM usuario WHERE nome = 'Bia'"),
                     d.banco(loja, "SELECT ativo FROM usuario WHERE nome = 'Bia'"))
        except TypeError:
            linha = None
        conferir("T5", "desmarcar 'Ativo' e marcar 'Tornar gerente' cria a Bia gerente e ativa, sem recusa",
                 all(passos) and criado and linha == (1, 1),
                 f"passos {passos}; 'Usuário criado.' {criado}; (gerente, ativo) da Bia {linha}")
    finally:
        rr.fechar()


def mapa_travado(loja, fotos, logs, conferir):
    rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "gerente"}, fotos, "t018_mapa")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        t = d.esperar(rr, lambda x: d.tem_texto(x, NOTA_MAPA), 30)
        rr.foto("-1-mapa")
        nota = d.tem_texto(t, NOTA_MAPA)
        clicou = clicar_abaixo_de(rr, "Ana", "Quem é gerente")
        time.sleep(0.5)
        # O botão só aparece se algo mudou. F2 regrava a parte à vista mesmo sem alteração.
        intacto = not d.tem_texto(rr.textos(), "Não salvo")
        u.base.xdo("key", "F2")
        t = d.esperar(rr, lambda x: d.tem_texto(x, RECUSA_MAPA) or "Salvo." in d.textos_limpos(x), 10)
        salvou = intacto and "Salvo." in d.textos_limpos(t)
        rr.foto("-2-depois")
        recusa = d.tem_texto(t, RECUSA_MAPA)
        linha = linha_da_ana(loja)
        conferir("T2", "o mapa mostra a nota e o clique no nome da gerente não a tira do cargo",
                 nota and clicou and salvou and not recusa and linha[1] == 1,
                 f"a nota {nota}; clicou {clicou}; salvou {salvou}; a recusa do núcleo apareceu {recusa}; "
                 f"(ativo, gerente, marcador) {linha}")
    finally:
        rr.fechar()


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"Falta o programa {p}")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t018-")
    os.makedirs(fotos, exist_ok=True)
    d.base.exigir_isolamento(TELA)  # T023 (parecer 115, B-1)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1920x1080x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    resultados, logs = {}, []

    def conferir(codigo, nome, certo, detalhe=""):
        resultados[codigo] = (bool(certo), nome, detalhe)

    loja = tempfile.mkdtemp(prefix="rustinho-t018-loja-")
    try:
        if xvfb.poll() is not None:
            sys.exit(f"Xvfb não abriu na tela {TELA}")
        try:
            d.preparar_loja_pela_tela(loja, fotos, logs)
            if not t9.esperar_raiz(loja, fotos, logs):
                conferir("T0", "a loja virou a raiz", False, "a linha-raiz não apareceu em 90 s")
            else:
                ficha_travada(loja, fotos, logs, conferir)
                mapa_travado(loja, fotos, logs, conferir)
                gerente_novo_ativo(loja, fotos, logs, conferir)
        except Exception as e:  # noqa: BLE001  (a falha conta e o roteiro segue para o fim)
            conferir("T0", "o roteiro chegou ao fim", False, repr(e))
        erros = [e for caminho in logs for e in tema.erros_de_script(caminho)]
        conferir("T3", f"zero TypeError/ReferenceError em {len(logs)} registros", not erros, "; ".join(erros[:5]))
    finally:
        xvfb.terminate()
        xvfb.wait()

    reprovado = False
    for codigo in sorted(resultados):
        certo, nome, detalhe = resultados[codigo]
        print(f"  {'✔' if certo else '✘'} {codigo} {nome}" + ("" if certo else f" — {detalhe}"))
        if certo:
            print(f"      {detalhe}")
        reprovado |= not certo
    certas = sum(1 for c in resultados.values() if c[0])
    print(f"\nRESULTADO: {certas} de {len(resultados)} conferências certas; fotos em {fotos}")
    sys.exit(1 if reprovado or len(resultados) != 5 else 0)


if __name__ == "__main__":
    main()
