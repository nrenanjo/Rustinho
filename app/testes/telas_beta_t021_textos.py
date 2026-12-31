#!/usr/bin/env python3
"""0.9.19 Beta, fase A (010, T021, P2; desenho A §5.5, PD1): a ficha de Usuários diz quantos gerentes quem está na
tela ainda pode criar.

- T1: no usuário novo, a gerente que criou a loja vê "Você ainda pode criar N gerentes." (o menor entre as
  permissões, 63 ÷ 3 = 21, e as mudanças que restam à conta, de 20) e a opção "Tornar gerente".
- T2: depois de criar a Bia gerente pela própria ficha, a contagem cai 1 (uma permissão e uma mudança a menos).
- T3: zero TypeError/ReferenceError nos registros.
- T4 (P6; desenho A §9.4, doc 23 R7): com um gerente só, a lista recomenda um segundo ("Recomendado: ter pelo menos
  dois gerentes…"); depois da Bia, a nota some.
- T5 (parecer 40, B-6): ao marcar "Tornar gerente", a nota recomenda uma senha maior.
- T6 (parecer 42, B-4 e decisão de 27/12): em Configurações › Loja, só a gerente vê "Minha senha" e a recomendação.
  O caixa, mesmo autorizado a entrar, troca a senha em Usuários.

- T7 (parecer 81, B-4): com o formulário de gerente aberto, o campo de confirmação fica inteiro na parte que rola e
  o "Salvar" no pé da ficha, dentro da janela; o roteiro clica nos dois (sem atalho de teclado).

- T8 (parecer 83, B-N1): numa janela de 500 de altura (a ficha precisa rolar), marcar "Tornar gerente" rola a ficha
  até o campo de confirmação. Depois de a pessoa rolar de volta, pelo teclado: o Shift+Tab leva a "Repita a senha"
  e a ficha rola até ele (com o campo de confirmação ainda fora da vista); o Enter ali leva ao campo de confirmação
  e a ficha rola até ele. (Um clique num campo fora da parte visível não chega a ele: por isso o teclado.)

Com as telas de antes da T021 (sem a contagem), T1, T2, T4, T5, T7 e T8 reprovam.

Uso: python3 telas_beta_t021_textos.py [pasta das fotos]. Precisa de Xvfb, xdotool e ImageMagick; o programa vem de
RUSTINHO_PROGRAMA. Rodar sempre isolado da rede (o executor confinado, ou o rodar_isolado.sh). Sai com 0 se aprovado.
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

os.environ.setdefault("RUSTINHO_TELA", ":98")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import telas_beta_t009 as t9  # noqa: E402  (a espera da linha-raiz)
import telas_dev2_protocolo4 as d  # noqa: E402  (os auxiliares do roteiro da Beta e a loja criada pela tela)
import tela_virtual  # noqa: E402

u, tema = d.u, d.tema
TELA = u.TELA
SEGUNDO = "Recomendado: ter pelo menos dois gerentes"
SENHA_CAIO = "caio-caixa-26"
CONTAGEM = re.compile(r"Você ainda pode criar (\d+) gerentes?\.")


def numero(textos):
    """O N de "Você ainda pode criar N gerentes." na tela, ou None."""
    for t in d.textos_limpos(textos):
        m = CONTAGEM.search(t)
        if m:
            return int(m.group(1))
    return None


def geo(rr, nome):
    """(x, y, largura, altura) do item `nome` na janela, pelas linhas GEO do programa, ou None."""
    for _, _, s in rr.textos():
        if s.startswith(f"GEO:{nome}:"):
            return tuple(float(v) for v in s.split(":", 2)[2].split(","))
    return None


def campo_e_salvar_a_vista(rr):
    """(certo, detalhe): o campo de confirmação acima do pé da ficha (fora do recorte) e o pé dentro da janela."""
    caixa, pe = geo(rr, "senhaDoGerenteQuePromoveCaixa"), geo(rr, "peDaFicha")
    _, _, _, altura = tema.janela_do_rustinho()
    # A ficha tem 400 de largura (o pé ocupa a largura dela): uma ficha mais estreita é o layout dividindo a largura.
    certo = (bool(caixa and pe) and caixa[1] >= 0 and caixa[1] + caixa[3] <= pe[1] and pe[1] + pe[3] <= altura
             and pe[2] >= 390)
    return certo, f"o campo {caixa}; o pé {pe}; a janela com {altura} de altura"


def clicar_no_meio(rr, nome):
    g = geo(rr, nome)
    if not g:
        return False
    px, py = rr.ponto(g[0] + g[2] / 2, g[1] + g[3] / 2)
    d.base.xdo("mousemove", str(px), str(py), "click", "1")
    time.sleep(0.2)
    return True


def digitar_senha(rr, clicou, senha, campo):
    def pronto(t):
        if any(txt == "Nome" and (x, y, "TESTE_ROTULO_COM_FOCO") in t for x, y, txt in t):
            return False
        if campo == "Repita a senha":
            return "repitaASenhaBrilho" in u.geos(t)
        # A primeira senha da ficha só tem dica. O Nome e a confirmação do gerente têm rótulo próprio.
        if campo in ("Pelo menos 4 caracteres", "Senha de gerente (pelo menos 4 caracteres)"):
            return (any(txt == campo for _, _, txt in t) and (0, 0, "TESTE_FOCO:") in t
                    and "repitaASenhaBrilho" not in u.geos(t)
                    and not any(txt == "TESTE_ROTULO_COM_FOCO" for _, _, txt in t))
        return any(txt == campo and (x, y, "TESTE_ROTULO_COM_FOCO") in t for x, y, txt in t)
    if not clicou or not pronto(d.esperar(rr, pronto, 5)):
        raise RuntimeError("o campo de senha não recebeu o foco")
    d.digitar(senha)


def contagem(loja, fotos, logs, conferir):
    rr = u.Rustinho(loja, "TelaUsuarios", {"comecarNovo": True}, fotos, "t021_contagem")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Como aparece na tela de entrada"), 30)
        t = d.esperar(rr, lambda x: numero(x) is not None, 10)
        rr.foto("-1-novo")
        antes = numero(t)
        opcao = d.tem_texto(t, "Tornar gerente")
        recomenda_antes = d.tem_texto(t, SEGUNDO)
        conferir("T1", "a ficha nova diz quantos gerentes ainda dá para criar e oferece 'Tornar gerente'",
                 antes is not None and 1 <= antes <= 21 and opcao, f"a contagem {antes}; 'Tornar gerente' {opcao}")
        passos = [rr.clicar("Como aparece na tela de entrada")]
        d.digitar("Bia")
        passos.append(rr.clicar("Tornar gerente"))
        tg = d.esperar(rr, lambda x: d.tem_texto(x, "Senha de um gerente (para confirmar)"), 10)
        recomenda = d.tem_texto(tg, "recomendamos uma frase curta")
        conferir("T5", "ao marcar 'Tornar gerente', a ficha recomenda uma senha maior (parecer 40, B-6)", recomenda,
                 f"a recomendação {recomenda}")
        passos.append(d.trazer_a_vista(rr, "Senha de gerente (pelo menos 4 caracteres)")
                      and rr.clicar("Senha de gerente (pelo menos 4 caracteres)"))
        digitar_senha(rr, passos[-1], "bia-gerente-26", "Senha de gerente (pelo menos 4 caracteres)")
        passos.append(rr.clicar("Repita a senha"))
        digitar_senha(rr, passos[-1], "bia-gerente-26", "Repita a senha")
        # T7 (parecer 81, B-4): com o formulário de gerente aberto, o campo de confirmação fica inteiro na parte que
        # rola (acima do pé da ficha), e o "Salvar" no pé, dentro da janela. Antes, o campo ficava na borda do recorte
        # (o clique caía fora) e o "Salvar" abaixo da janela.
        inteiros, detalhe = campo_e_salvar_a_vista(rr)
        conferir("T7", "o campo de confirmação e o 'Salvar' ficam inteiros à vista", inteiros, detalhe)
        passos.append(inteiros and clicar_no_meio(rr, "senhaDoGerenteQuePromoveCaixa"))
        digitar_senha(rr, passos[-1], d.base.SENHA["Ana"], "Senha de um gerente (para confirmar)")
        passos.append(inteiros and rr.clicar("Salvar"))
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Usuário criado."), 30)
        criado = d.tem_texto(t, "Usuário criado.")
        # Volta ao usuário novo: a contagem é de quem está na tela, e a ficha da Bia (já gerente) não a mostra.
        d.base.xdo("key", "Escape")
        time.sleep(0.5)
        rr.fechar()
        rr = u.Rustinho(loja, "TelaUsuarios", {"comecarNovo": True}, fotos, "t021_contagem_depois")
        logs.append(rr.saida)
        rr.entrar("Ana")
        d.esperar(rr, lambda x: d.tem_texto(x, "Como aparece na tela de entrada"), 30)
        t = d.esperar(rr, lambda x: numero(x) is not None, 10)
        rr.foto("-2-depois")
        depois = numero(t)
        conferir("T2", "depois de criar a Bia gerente, a contagem cai 1",
                 all(passos) and criado and antes is not None and depois == antes - 1,
                 f"passos {passos}; 'Usuário criado.' {criado}; a contagem {antes} → {depois}")
        recomenda_depois = d.tem_texto(t, SEGUNDO)
        conferir("T4", "com um gerente só, a tela recomenda um segundo; com dois, a nota some",
                 recomenda_antes and criado and not recomenda_depois,
                 f"com a Ana só {recomenda_antes}; com a Bia {recomenda_depois}")
    finally:
        rr.fechar()


def redimensionar(largura, altura):
    """Muda o tamanho da janela do Rustinho (como em `telas_usuarios_t084.py`)."""
    s = subprocess.run(["xdotool", "search", "--onlyvisible", "--class", "rustinho"],
                       env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
    for j in s.stdout.split():
        d.base.xdo("windowsize", j, str(largura), str(altura))
        d.base.xdo("windowmove", j, "0", "0")
    time.sleep(1.0)
    return bool(s.stdout.split())


def campo_no_recorte(rr, nome="senhaDoGerenteQuePromoveCaixa"):
    """(certo, detalhe): o campo `nome` inteiro dentro da parte que rola, e o pé dentro da janela."""
    caixa, rol, pe = (geo(rr, nome), geo(rr, "rolagemDaFicha"), geo(rr, "peDaFicha"))
    _, _, _, altura = tema.janela_do_rustinho()
    certo = (bool(caixa and rol and pe) and caixa[1] >= rol[1] - 1 and caixa[1] + caixa[3] <= rol[1] + rol[3] + 1
             and pe[1] + pe[3] <= altura)
    return certo, f"o campo {caixa}; a parte que rola {rol}; o pé {pe}; a janela com {altura}"


def janela_baixa(loja, fotos, logs, conferir):
    """T8 (parecer 83, B-N1): numa janela de 500 de altura a ficha precisa rolar; ao marcar "Tornar gerente" ela rola
    até o campo de confirmação, e o Enter em "Repita a senha" também (depois de a pessoa rolar de volta)."""
    rr = u.Rustinho(loja, "TelaUsuarios", {"comecarNovo": True}, fotos, "t021_janela_baixa")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        d.esperar(rr, lambda x: d.tem_texto(x, "Como aparece na tela de entrada"), 30)
        # Com a taxa de comissão fora da ficha, os dois campos já cabem aos 600.
        mudou = redimensionar(1280, 500)
        d.esperar(rr, lambda x: d.tem_texto(x, "Como aparece na tela de entrada"), 10)
        passos = [mudou, rr.clicar("Como aparece na tela de entrada")]
        d.digitar("Dani")
        passos.append(rr.clicar("Tornar gerente"))
        d.esperar(rr, lambda x: d.tem_texto(x, "Senha de um gerente (para confirmar)"), 10)
        time.sleep(1.0)
        marcou, det1 = campo_no_recorte(rr)
        rr.foto("-1-marcou")
        # A pessoa põe o cursor no campo de confirmação (à vista), rola a ficha de volta para cima e segue pelo
        # teclado: Shift+Tab até "Repita a senha" e, ali, Enter.
        passos.append(clicar_no_meio(rr, "senhaDoGerenteQuePromoveCaixa"))
        g = geo(rr, "rolagemDaFicha")
        if g:
            px, py = rr.ponto(g[0] + g[2] / 2, g[1] + 60)
            d.base.xdo("mousemove", str(px), str(py), "click", "--repeat", "8", "4")
            time.sleep(0.6)
        # A ficha precisa rolar mesmo: no topo, os dois campos ficam fora da parte visível (senão nada se prova).
        precisa = not campo_no_recorte(rr)[0] and not campo_no_recorte(rr, "repitaASenhaCaixa")[0]
        d.base.xdo("key", "shift+Tab")
        time.sleep(0.6)
        tab, det2 = campo_no_recorte(rr, "repitaASenhaCaixa")
        # Depois do Shift+Tab, o campo de confirmação continua fora da vista: o Enter é que precisa rolar.
        precisa_enter = not campo_no_recorte(rr)[0]
        rr.foto("-2-tab")
        d.base.xdo("key", "Return")
        time.sleep(0.6)
        enter, det3 = campo_no_recorte(rr)
        rr.foto("-3-enter")
        conferir("T8", "numa janela baixa, a ficha rola até o campo que recebe o cursor (ao marcar, no Shift+Tab e "
                 "no Enter)",
                 all(passos) and precisa and marcou and tab and precisa_enter and enter,
                 f"passos {passos}; a ficha precisa rolar {precisa}; ao marcar: {marcou} ({det1}); no Shift+Tab: "
                 f"{tab} ({det2}); o Enter precisa rolar {precisa_enter}; no Enter: {enter} ({det3})")
    finally:
        rr.fechar()


def recomendacao_so_para_gerente(loja, fotos, logs, conferir):
    """T6 (parecer 42, B-4): em "Minha senha", a recomendação de senha de gerente aparece para a gerente e não para
    um caixa."""
    rr = u.Rustinho(loja, "TelaUsuarios", {"comecarNovo": True}, fotos, "t021_caixa")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        d.esperar(rr, lambda x: d.tem_texto(x, "Como aparece na tela de entrada"), 30)
        passos = [rr.clicar("Como aparece na tela de entrada")]
        d.digitar("Caio")
        passos.append(d.trazer_a_vista(rr, "Repita a senha") and rr.clicar("Pelo menos 4 caracteres"))
        digitar_senha(rr, passos[-1], SENHA_CAIO, "Pelo menos 4 caracteres")
        passos.append(rr.clicar("Repita a senha"))
        digitar_senha(rr, passos[-1], SENHA_CAIO, "Repita a senha")
        d.base.xdo("key", "Return")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Usuário criado."), 30)
        criado = d.tem_texto(t, "Usuário criado.")
    finally:
        rr.fechar()
    if not criado:
        raise RuntimeError("a criação do caixa não foi confirmada")
    vistas = {}
    for quem, senha in (("Caio", SENHA_CAIO), ("Ana", None)):
        rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "loja"}, fotos, f"t021_minha_senha_{quem}")
        logs.append(rr.saida)
        try:
            # O `entrar` dos roteiros usa a senha da tabela `SENHA` (a do Caio entra nela aqui).
            if senha is not None:
                d.base.SENHA[quem] = senha
            rr.entrar(quem)
            if quem == "Caio":
                pedido = d.esperar(rr, lambda x: d.tem_texto(x, "Liberar"), 30)
                passos.append(d.tem_texto(pedido, "Configurações da loja")
                              and d.tem_texto(pedido, "Liberar") and not d.tem_texto(pedido, "Trocar minha senha"))
                digitar_senha(rr, passos[-1], d.base.SENHA["Ana"], "Senha do gerente")
                passos.append(rr.clicar("Liberar"))
            t = d.esperar(rr, lambda x: d.tem_texto(x, "Nome da loja") and not d.tem_texto(x, "Liberar"), 30)
            passos.append(d.tem_texto(t, "Nome da loja") and not d.tem_texto(t, "Liberar"))
            rr.foto("-1")
            vistas[quem] = tuple(d.tem_texto(t, texto) for texto in (
                "Senha atual", "Repita a nova senha", "Trocar minha senha", "Recomendamos uma senha maior"))
        finally:
            rr.fechar()
    conferir("T6", "a gerente vê a troca de senha e a recomendação. O caixa autorizado a entrar na Loja não vê as duas",
             all(passos) and criado and vistas.get("Caio") == (False,) * 4 and vistas.get("Ana") == (True,) * 4,
             f"passos {passos}, usuário criado {criado}, campos, botão e recomendação {vistas}")


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"Falta o programa {p}")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t021-")
    os.makedirs(fotos, exist_ok=True)
    d.base.exigir_isolamento(TELA)  # T023 (parecer 115, B-1)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1920x1080x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    resultados, logs = {}, []

    def conferir(codigo, nome, certo, detalhe=""):
        resultados[codigo] = (bool(certo), nome, detalhe)

    loja = tempfile.mkdtemp(prefix="rustinho-t021-loja-")
    try:
        if xvfb.poll() is not None:
            sys.exit(f"Xvfb não abriu na tela {TELA}")
        try:
            d.preparar_loja_pela_tela(loja, fotos, logs)
            if not t9.esperar_raiz(loja, fotos, logs):
                conferir("T0", "a loja virou a raiz", False, "a linha-raiz não apareceu em 90 s")
            else:
                contagem(loja, fotos, logs, conferir)
                recomendacao_so_para_gerente(loja, fotos, logs, conferir)
                # Esta ficha fica incompleta e será retomada no próximo acesso.
                janela_baixa(loja, fotos, logs, conferir)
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
    sys.exit(1 if reprovado or len(resultados) != 8 else 0)


if __name__ == "__main__":
    main()
