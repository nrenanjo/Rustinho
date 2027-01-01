#!/usr/bin/env python3
"""0.9.19 Beta, fase A (010, T022, P6; parecer 81, B-5; emenda do parecer 87, B-1): as telas dos gerentes que a T021
deixou sem prova de tela.

- G0: na loja criada pela tela, a Ana cria pela ficha um caixa (o Caio) e 8 gerentes: a loja fica com 9 gerentes
  ativos (`GERENTES_SEM_ESCOLHER = 8`, `nucleo/src/troca/protocolo4/acao.rs`).
- G1a (P5): o Caio (caixa) pede "Mexer nos usuários". A janelinha abre sem a lista; a senha certa
  de um gerente, sem o nome, volta com o `TEXTO_ESCOLHA_O_GERENTE` e a lista "Seu nome" (`gerenteEscolhido`,
  `app/qml/PedirGerente.qml`) aparece com os 9 nomes.
- G1b: escolher a Elisa na lista e digitar a senha dela abre a tela (o "Mexer nos usuários" some e a ficha aparece).
- G2a (P4): numa loja montada pelo núcleo (`montar_loja_de_gerentes` em `nucleo/tests/estavel/main.rs`) em que a conta
  da Ana tem 1 mudança, a ficha diz "Você ainda pode criar 1 gerente.", e marcar "Tornar gerente" mostra a nota
  `notaUltimaMudanca` (`app/qml/TelaUsuarios.qml`), que antes de marcar não aparece.
- G2b: na mesma loja, em Configurações › Loja, a nota `mudancasRestantes` (`app/qml/TelaConfiguracoes.qml`) diz que é a
  última mudança.
- G3 (N = 0): numa loja montada pelo núcleo em que a Ana não tem mais mudanças, "Tornar gerente" some e a nota
  `notaPodeCriar` mostra o `TEXTO_SEM_MUDANCAS` (`nucleo/src/troca/protocolo4/contas.rs`).
- G1c, G1d e G1e (T023; parecer 116, M-3): na mesma loja de 9 gerentes, a Ana (gerente) em Fiscal › Ligar, na troca de
  ambiente das notas fiscais e na conferência da autorização de uma compra: a senha sem nome volta com o pedido do nome
  e a lista "Seu nome"; com a Elisa escolhida, a ação acontece (auditoria ou compra gravada). Antes, só o PedirGerente
  tinha a lista: beco sem saída.
- B5a, B5d e B5e (T023; parecer 116, B-5): no pedido da senha do caixa (PedirGerente), na troca de ambiente e na
  conferência da compra, com o nome escolhido e a senha
  certa, o Esc durante "Conferindo a senha…" (o Rustinho disputado) fecha a janelinha sem gravar nada, e ela reabre
  limpa. (A seta e o Esc do login são o A8 e o A9 do `telas_beta_t019_aperto.py`; os do Fiscal, o A1 a A4 e o A7; o
  painel do código de recuperação e o fechar sem anotar, o T8 do `telas_beta_t009.py`.)
- G1f (T023; parecer 116, M-2 e M-3): o Caio (caixa) libera as Configurações, muda "Cancelar venda" na parte Gerente e
  salva: a senha da ação é pedida uma vez só (sem o PedirGerente de novo), a janelinha da ação mostra a lista quando o
  núcleo pede o nome e, com a Elisa, salva. Precisa do núcleo do lote 3 (PQ-3): com o núcleo de `3deaa9a` reprova.
- G3b (T023, §3.1; 017): com 0 mudanças, a nota de Configurações › Loja diz que a conta continua entrando e ainda pode sair.
- G4: zero TypeError/ReferenceError nos registros.

Decisão (emenda do parecer 87, B-1): a conta da "última mudança" e o N = 0 são montados pelo núcleo (cerca de 20
criações de gerente pela tela levariam minutos); a tela cria gerentes só no G0/G1.

Os textos do núcleo são lidos do código (as constantes), para a tela ser conferida contra o mesmo texto.

Com a lista do pedido sempre à vista (o `visible: pedido.gerentes.length > 0` tirado do `PedirGerente.qml`), o G1a
reprova; com as telas de antes da T021, G1a, G2a, G2b e G3 reprovam.

Uso: python3 telas_beta_t022_gerentes.py [pasta das fotos]. Precisa de Xvfb, xdotool, ImageMagick e cargo; o programa
vem de RUSTINHO_PROGRAMA. Rodar sempre isolado da rede (o executor confinado, ou o rodar_isolado.sh). Sai com 0 se
aprovado.
"""

import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

os.environ.setdefault("RUSTINHO_TELA", ":57")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import telas_beta_t009 as t9  # noqa: E402  (a espera da linha-raiz)
import telas_beta_t019_aperto as t19  # noqa: E402  (o pedido do Fiscal e o clique que rola até o botão)
import telas_beta_t021_textos as t21  # noqa: E402  (a geometria dos itens com nome e o clique no meio deles)
import telas_dev2_protocolo4 as d  # noqa: E402  (os auxiliares do roteiro da Beta e a loja criada pela tela)
import tela_virtual  # noqa: E402

u, tema = d.u, d.tema
TELA = u.TELA
RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

CAIXA, SENHA_CAIXA = "Caio", "caio-caixa-26"
GERENTES = ["Davi", "Elisa", "Fabio", "Gina", "Hugo", "Iara", "Joana", "Lia"]
ESCOLHIDO = "Elisa"
BOTAO_MEXER = "Mexer nos usuários"


def digitar_exato(texto):
    """Digita `texto` letra por letra pelo XTest, sem depender do teclado da máquina (T023, CI 48129409767).

    O `xdotool type` da CI (Ubuntu 24.04) prende a letra que falta no teclado a uma tecla livre com um símbolo só, e o
    X a completa com as duas caixas: sem Shift sai a minúscula, e "PRODUÇÃO" chegava como "PRODUçãO" (o Rustinho
    recusa, com razão). Aqui a tecla livre recebe a letra exata nos dois níveis, então sai sempre a letra pedida.
    Sem o python-xlib (E-C1 da T024c), código 3: INCONCLUSIVO, nunca aprovado."""
    try:
        from Xlib import X, display
        from Xlib.ext import xtest
    except ImportError:
        print("INCONCLUSIVO: falta o python-xlib para digitar a confirmação", flush=True)
        sys.exit(3)
    dsp = display.Display(TELA)
    try:
        minimo = dsp.display.info.min_keycode
        mapa = dsp.get_keyboard_mapping(minimo, dsp.display.info.max_keycode - minimo + 1)
        livre = next((minimo + i for i, simbolos in enumerate(mapa) if not any(simbolos)), None)
        if livre is None:
            raise RuntimeError("o teclado virtual não tem tecla livre para digitar a confirmação")
        try:
            for letra in texto:
                cp = ord(letra)
                simbolo = cp if cp < 0x100 else 0x01000000 + cp
                dsp.change_keyboard_mapping(livre, [(simbolo, simbolo)])
                dsp.sync()
                time.sleep(0.1)
                xtest.fake_input(dsp, X.KeyPress, livre)
                xtest.fake_input(dsp, X.KeyRelease, livre)
                dsp.sync()
                time.sleep(0.05)
        finally:
            dsp.change_keyboard_mapping(livre, [(0, 0)])
            dsp.sync()
    finally:
        dsp.close()


def campo_recebeu(rr, texto, prazo=5):
    """O campo mostra exatamente `texto` (a linha TOQUE do campo traz o valor dele)."""
    fim = time.time() + prazo
    while True:
        if any(t.startswith("TOQUE:campo|") and f"|{texto}|" in t for _, _, t in rr.textos()):
            return True
        if time.time() >= fim:
            return False
        time.sleep(0.3)
# T023 (§3.1; parecer 115, M-5): os mesmos textos em Usuários e em Configurações; 017: com 0 mudanças, as duas saídas valem.
ULTIMA = ("Esta é a última mudança desta conta. Depois dela, não dará mais para trocar a senha nem criar gerentes com "
          "ela, mas a conta continua entrando normalmente.")
SEM_MUDANCAS_CONFIG = ("Esta conta de gerente já usou todas as mudanças: a senha não pode mais ser trocada nem dá para "
                       "criar gerentes com ela. A conta continua entrando normalmente, e você ainda pode deixar "
                       "de ser gerente ou sair da loja.")
PODE_UM = "Você ainda pode criar 1 gerente."
CHAVE_COMPRA = "35261011222333000181550010000123451000000014"
PROTOCOLO_COMPRA = "135260000000001"
EXEMPLO_XML = os.path.join(RAIZ, "nucleo", "tests", "pki", "xml", "r13_venda.xml")


def senha_de(nome):
    return f"{nome.lower()}-gerente-26"


def constante(arquivo, nome):
    """O texto de uma constante `pub const NOME: &str = "…";` do núcleo (com a continuação de linha do Rust)."""
    with open(os.path.join(RAIZ, arquivo), encoding="utf-8") as f:
        fonte = f.read()
    m = re.search(rf'pub const {nome}: &str =\s*"((?:[^"\\]|\\.)*)"', fonte, re.S)
    if not m:
        raise RuntimeError(f"a constante {nome} não está em {arquivo}")
    return re.sub(r"\\\n\s*", "", m.group(1)).replace('\\"', '"')


TEXTO_ESCOLHA = constante("nucleo/src/troca/protocolo4/acao.rs", "TEXTO_ESCOLHA_O_GERENTE")
TEXTO_SEM_MUDANCAS = constante("nucleo/src/troca/protocolo4/contas.rs", "TEXTO_SEM_MUDANCAS")


def tem_geo(textos, nome):
    return any(t.startswith(f"GEO:{nome}:") for _, _, t in textos)


def texto_de(textos, nome):
    """O texto do item `nome` (a linha de texto no mesmo centro da linha GEO dele), ou None se ele não está à vista."""
    centros = [(x, y) for x, y, t in textos if t.startswith(f"GEO:{nome}:")]
    if not centros:
        return None
    x, y = centros[0]
    for xx, yy, t in textos:
        if abs(xx - x) <= 1 and abs(yy - y) <= 1 and not t.startswith(("GEO:", "RET:", "TOQUE:", "TESTE_")):
            return t
    return ""


def tem_exato(textos, texto):
    return any(d.base.simples(t) == d.base.simples(texto) for t in d.textos_limpos(textos))


def contar(loja, sql, *p):
    """Uma contagem no banco da loja (o programa pode estar gravando: tenta de novo)."""
    for _ in range(20):
        try:
            return d.banco(loja, sql, *p)
        except sqlite3.OperationalError:
            time.sleep(0.3)
    return d.banco(loja, sql, *p)


def gerentes_ativos(loja):
    return contar(loja, "SELECT COUNT(*) FROM usuario WHERE gerente = 1 AND ativo = 1")


def criar_pela_ficha(loja, fotos, logs, nome, senha, gerente):
    """A Ana cria `nome` pela ficha de Usuários (gerente ou caixa), como no T2/T6 do roteiro da T021. Devolve (certo,
    detalhe); o certo vem do banco (a pessoa gravada, com o papel pedido)."""
    rr = u.Rustinho(loja, "TelaUsuarios", {"comecarNovo": True}, fotos, f"t022_criar_{nome}")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        dica = "Como aparece na tela de entrada"
        t = d.esperar(rr, lambda x: d.tem_texto(x, dica) or d.tem_texto(x, "Anotação retomada."), 30)
        passos = [d.tem_texto(t, dica) and not d.tem_texto(t, "Anotação retomada.") and rr.clicar(dica)]
        if passos[-1]:
            d.digitar(nome)
        if gerente and all(passos):
            passos.append(rr.clicar("Tornar gerente"))
            d.esperar(rr, lambda x: d.tem_texto(x, "Senha de um gerente (para confirmar)"), 10)
        primeira = "Senha de gerente (pelo menos 4 caracteres)" if gerente else "Pelo menos 4 caracteres"
        passos.append(all(passos) and d.trazer_a_vista(rr, primeira if gerente else "Repita a senha")
                      and rr.clicar(primeira))
        if passos[-1]:
            d.digitar(senha)
        passos.append(all(passos) and rr.clicar("Repita a senha"))
        if passos[-1]:
            d.digitar(senha)
        if gerente and all(passos):
            passos.append(t21.clicar_no_meio(rr, "senhaDoGerenteQuePromoveCaixa"))
            if passos[-1]:
                d.digitar(d.base.SENHA["Ana"])
                passos.append(rr.clicar("Salvar"))
        elif all(passos):
            d.base.xdo("key", "Return")
        # O banco muda antes de a tela retirar a anotação. Encerrar ali a deixaria para a ficha seguinte.
        if all(passos):
            t = d.esperar(rr, lambda x: d.tem_texto(x, "Usuário criado."), 40)
            passos.append(d.tem_texto(t, "Usuário criado."))
        sql = "SELECT COUNT(*) FROM usuario WHERE nome = ? AND ativo = 1 AND gerente = ?"
        gravado = contar(loja, sql, nome, 1 if gerente else 0) == 1
        if not all(passos) or not gravado:
            rr.foto("-falhou")
        return all(passos) and gravado, f"{nome}: passos {passos}, gravado {gravado}"
    finally:
        rr.fechar()


def nove_gerentes(fotos, logs, conferir):
    """G0, G1a e G1b: a loja criada pela tela, com 9 gerentes criados pela ficha, e o pedido da senha de um caixa."""
    loja = tempfile.mkdtemp(prefix="rustinho-t022-g1-")
    d.preparar_loja_pela_tela(loja, fotos, logs)
    if not t9.esperar_raiz(loja, fotos, logs):
        conferir("G0", "a loja virou a raiz", False, "a linha-raiz não apareceu em 90 s")
        return
    comeco = time.monotonic()
    feitos = [criar_pela_ficha(loja, fotos, logs, CAIXA, SENHA_CAIXA, False)]
    for nome in GERENTES:
        feitos.append(criar_pela_ficha(loja, fotos, logs, nome, senha_de(nome), True))
    print(f"MEDIDA: o caixa e os 8 gerentes pela ficha em {time.monotonic() - comeco:.0f} s", flush=True)
    ativos = gerentes_ativos(loja)
    conferir("G0", "a Ana criou pela ficha um caixa e 8 gerentes (9 gerentes ativos)",
             all(c for c, _ in feitos) and ativos == 9,
             f"{ativos} gerentes ativos; " + "; ".join(det for _, det in feitos))
    if ativos != 9:
        conferir("G1a", "acima de 8 gerentes, a senha sem nome pede o nome e mostra a lista", False,
                 "não medido: a loja não ficou com 9 gerentes")
        conferir("G1b", "escolher o nome e digitar a senha dele abre a tela", False, "não medido")
        return

    d.base.SENHA[CAIXA] = SENHA_CAIXA
    rr = u.Rustinho(loja, "TelaUsuarios", {}, fotos, "t022_g1_caixa")
    logs.append(rr.saida)
    try:
        rr.entrar(CAIXA)
        d.esperar(rr, lambda x: tem_exato(x, BOTAO_MEXER), 30)
        passos = [rr.clicar(BOTAO_MEXER)]
        t = d.esperar(rr, lambda x: tem_exato(x, "Liberar"), 15)
        rr.foto("-1-pedido")
        lista_antes = tem_geo(t, "gerenteEscolhido")
        # A senha certa de um gerente, sem o nome: com 9 gerentes, o núcleo pede o nome.
        passos.append(d.clicar_abaixo(rr, "Senha do gerente", 40))
        if passos[-1]:
            d.digitar(senha_de(ESCOLHIDO))
            d.base.xdo("key", "Return")
        t = d.esperar(rr, lambda x: tem_geo(x, "gerenteEscolhido") and d.tem_texto(x, TEXTO_ESCOLHA), 30)
        rr.foto("-2-escolha")
        lista = tem_geo(t, "gerenteEscolhido")
        pediu = d.tem_texto(t, TEXTO_ESCOLHA)
        rotulo = tem_exato(t, "Seu nome")
        nomes = []
        if abrir_lista_de_gerentes(rr):
            t = d.esperar(rr, lambda x: tem_exato(x, ESCOLHIDO), 10)
            rr.foto("-3-lista")
            nomes = sorted({tx for tx in d.textos_limpos(t) if tx in ["Ana"] + GERENTES})
        conferir("G1a", "acima de 8 gerentes, a janelinha abre sem a lista; a senha sem nome volta com o pedido do "
                 "nome e a lista 'Seu nome' com os 9 gerentes",
                 all(passos) and not lista_antes and lista and pediu and rotulo and nomes == sorted(["Ana"] + GERENTES),
                 f"passos {passos}; a lista antes da senha {lista_antes}; depois {lista}; o texto '{TEXTO_ESCOLHA}' "
                 f"{pediu}; o rótulo 'Seu nome' {rotulo}; os nomes na lista {nomes}")
        escolheu = bool(nomes) and d.clicar_ultimo(rr, ESCOLHIDO)
        time.sleep(0.8)
        t = rr.textos()
        g = t21.geo(rr, "gerenteEscolhido")
        # O nome escolhido fica dentro da seleção (o texto mostrado pelo ComboBox), com a lista já fechada.
        mostrado = bool(g) and any(tx == ESCOLHIDO and g[0] <= x <= g[0] + g[2] and g[1] <= y <= g[1] + g[3]
                                   for x, y, tx in t) and not tem_exato(t, "Joana")
        # B5a (116 B-5): com o nome escolhido e a senha certa, o Esc durante "Conferindo a senha…" (o Rustinho
        # disputado) fecha o pedido sem abrir a tela; pedir de novo abre o pedido, e o G1b segue dali.
        clicou = d.clicar_abaixo(rr, "Senha do gerente", 40)
        if clicou:
            with t19.Disputado(rr.p.pid, lacos=15):
                t19.enviar(senha_de(ESCOLHIDO), "Escape")
                time.sleep(1.5)
            t19.esperar_conferencia()
        t = rr.textos()
        rr.foto("-3b-desistiu")
        fechou = (not tem_exato(t, "Liberar") and not d.tem_texto(t, t19.ESPERA) and tem_exato(t, BOTAO_MEXER)
                  and rr.p.poll() is None)
        reabriu = rr.clicar(BOTAO_MEXER)
        t = d.esperar(rr, lambda x: tem_exato(x, "Liberar"), 15)
        reabriu = reabriu and tem_exato(t, "Liberar")
        if reabriu and not tem_geo(t, "gerenteEscolhido"):
            senha_pede_o_nome(rr, "Senha do gerente", 40)
        de_novo = reabriu and escolher_na_lista(rr, ESCOLHIDO)
        conferir("B5a", "o pedido da senha (PedirGerente): o Esc durante 'Conferindo a senha…' fecha sem abrir a tela, "
                 "e pedir de novo funciona", clicou and fechou and reabriu and de_novo,
                 f"digitou {clicou}; fechou sem abrir a tela {fechou}; reabriu {reabriu}; escolheu de novo {de_novo}")
        passos.append(d.clicar_abaixo(rr, "Senha do gerente", 40))
        if passos[-1]:
            d.digitar(senha_de(ESCOLHIDO))
            d.base.xdo("key", "Return")
        # Usuários abre na leitura. A ficha vazia fica em Novo usuário.
        t = d.esperar(rr, lambda x: not tem_exato(x, "Liberar") and not tem_exato(x, BOTAO_MEXER)
                      and tem_exato(x, "Novo usuário"), 30)
        rr.foto("-4-aberta")
        aberta = (not tem_exato(t, "Liberar") and not tem_exato(t, BOTAO_MEXER)
                  and tem_exato(t, "Novo usuário") and rr.clicar("Novo usuário"))
        if aberta:
            t = d.esperar(rr, lambda x: d.tem_texto(x, "Como aparece na tela de entrada"), 10)
            aberta = d.tem_texto(t, "Como aparece na tela de entrada")
        conferir("G1b", f"escolher '{ESCOLHIDO}' na lista e digitar a senha dela abre a tela",
                 all(passos) and escolheu and mostrado and aberta,
                 f"passos {passos}; escolheu {escolheu}; o nome na seleção {mostrado}; a tela aberta {aberta}")
    finally:
        rr.fechar()
    outras_janelinhas(loja, fotos, logs, conferir)
    operador_salva_o_gerente(loja, fotos, logs, conferir)


def abrir_lista_de_gerentes(rr):
    # O seletor já existe no primeiro quadro, antes de o vão crescer. Durante a mudança o clique é descartado.
    def pronta(t):
        fundo = d.base.geos_de(t, "fundoDaJanelinha")
        return (fundo and d.base.dentro_do_vao(fundo[-1], d.base.vao_da_tela(t))
                and tem_geo(t, "gerenteEscolhidoCombo") and not any(s == "TESTE_CLIQUE_DESCARTADO:1" for _, _, s in t))

    t = rr.esperar_vao(pronta)
    if not pronta(t) or not d.base.vao_da_tela(t)["parado"]:
        return False
    x, y, w, h = d.base.geos_de(t, "gerenteEscolhidoCombo")[-1]
    px, py = rr.ponto(x + w / 2, y + h / 2)
    d.base.xdo("mousemove", str(px), str(py), "click", "1")
    return True


def escolher_na_lista(rr, nome):
    """Abre a lista 'Seu nome' (gerenteEscolhido) e clica em `nome`; devolve se o nome ficou na seleção."""
    if not abrir_lista_de_gerentes(rr):
        return False
    t = d.esperar(rr, lambda x: tem_exato(x, "Joana"), 10)
    if not tem_exato(t, "Joana") or not d.clicar_ultimo(rr, nome):
        return False
    time.sleep(0.8)
    t = rr.textos()
    g = t21.geo(rr, "gerenteEscolhido")
    return bool(g) and any(tx == nome and g[0] <= x <= g[0] + g[2] and g[1] <= y <= g[1] + g[3] for x, y, tx in t)


def senha_pede_o_nome(rr, rotulo_senha, dy=40):
    """Digita a senha certa da Elisa sem escolher o nome; devolve (lista antes, lista e pedido do nome depois)."""
    antes = tem_geo(rr.textos(), "gerenteEscolhido")
    clicou = d.clicar_abaixo(rr, rotulo_senha, dy)
    if not clicou:
        return False, False
    d.digitar(senha_de(ESCOLHIDO))
    d.base.xdo("key", "Return")
    t = d.esperar(rr, lambda x: tem_geo(x, "gerenteEscolhido") and d.tem_texto(x, TEXTO_ESCOLHA), 30)
    return not antes, tem_geo(t, "gerenteEscolhido") and d.tem_texto(t, TEXTO_ESCOLHA)


def com_o_nome(rr, rotulo_senha, dy=40):
    """Escolhe a Elisa na lista e digita a senha dela (Enter)."""
    escolheu = escolher_na_lista(rr, ESCOLHIDO)
    clicou = d.clicar_abaixo(rr, rotulo_senha, dy)
    if not (escolheu and clicou):
        return False
    d.digitar(senha_de(ESCOLHIDO))
    d.base.xdo("key", "Return")
    return True


def desistir_com_o_nome(rr, rotulo_senha, dy, titulo):
    """116 B-5: escolhe a Elisa, digita a senha dela e manda o Enter e o Esc juntos (a mesma fila do X), com o Rustinho
    disputado (a conferência dura uns segundos): o Esc chega durante "Conferindo a senha…". Devolve (os passos deram
    certo, a janelinha fechou, o programa continua aberto)."""
    escolheu = escolher_na_lista(rr, ESCOLHIDO)
    clicou = d.clicar_abaixo(rr, rotulo_senha, dy)
    if not (escolheu and clicou):
        return False, False, rr.p.poll() is None
    with t19.Disputado(rr.p.pid, lacos=15):
        t19.enviar(senha_de(ESCOLHIDO), "Escape")
        time.sleep(1.5)
    t19.esperar_conferencia()
    t = rr.textos()
    return True, not d.tem_texto(t, titulo) and not d.tem_texto(t, t19.ESPERA), rr.p.poll() is None


def passar_o_pedido(rr):
    """O pedido da senha (PedirGerente, "Liberar") com 9 gerentes: a senha sem o nome traz a lista; com a Elisa, passa.
    Devolve se o pedido fechou."""
    if not tem_exato(rr.textos(), "Liberar"):
        return True
    _, pediu = senha_pede_o_nome(rr, "Senha do gerente", 40)
    if not pediu or not com_o_nome(rr, "Senha do gerente", 40):
        return False
    t = d.esperar(rr, lambda x: not tem_exato(x, "Liberar"), 30)
    return not tem_exato(t, "Liberar")


CONFIRMAR_ACAO = "Confirme com a senha do gerente para concluir esta ação"


def operador_salva_o_gerente(loja, fotos, logs, conferir):
    """G1f (T023; parecer 116, M-2 e M-3): o Caio (caixa) libera as Configurações com a senha da Elisa, muda "Cancelar
    venda" na parte Gerente e salva. A senha da ação é pedida uma vez só, na janelinha da ação (sem o PedirGerente de
    novo); a senha sem o nome volta com o pedido do nome e a lista dentro dessa janelinha; com a Elisa, salva. Antes, o
    salvar abria o PedirGerente e depois a janelinha (a senha duas vezes), e a janelinha não tinha a lista."""
    rr = u.Rustinho(loja, "TelaConfiguracoes", {}, fotos, "t022_g1f_operador")
    logs.append(rr.saida)
    try:
        rr.entrar(CAIXA)
        t = d.esperar(rr, lambda x: tem_exato(x, "Senha do gerente"), 30)
        liberou = rr.clicar("Senha do gerente")
        d.esperar(rr, lambda x: tem_exato(x, "Liberar"), 15)
        liberou = liberou and passar_o_pedido(rr)
        rr.foto("-1-liberado")
        # A pílula fica no alto fixo (o clicar_visivel não clica ali); ela pede a senha da parte Gerente de novo.
        pilula = rr.clicar("Gerente")
        d.esperar(rr, lambda x: tem_exato(x, "Liberar") or tem_exato(x, "Cancelar venda"), 15)
        liberou = liberou and passar_o_pedido(rr)
        t = d.esperar(rr, lambda x: tem_exato(x, "Cancelar venda"), 15)
        marcou = t19.clicar_visivel(rr, "Cancelar venda")
        time.sleep(0.6)
        salvou = rr.clicar("Salvar")
        t = d.esperar(rr, lambda x: d.tem_texto(x, CONFIRMAR_ACAO) or tem_exato(x, "Liberar"), 20)
        rr.foto("-2-salvar")
        uma_vez = d.tem_texto(t, CONFIRMAR_ACAO) and not tem_exato(t, "Liberar")
        sem_lista, pediu = senha_pede_o_nome(rr, "Senha do gerente", 40) if uma_vez else (False, False)
        rr.foto("-3-pediu-o-nome")
        passos = com_o_nome(rr, "Senha do gerente", 40) if pediu else False
        t = d.esperar(rr, lambda x: tem_exato(x, "Salvo."), 30)
        rr.foto("-4-salvo")
        salvo = tem_exato(t, "Salvo.") and not d.tem_texto(t, CONFIRMAR_ACAO)
        conferir("G1f", "operador salva a parte Gerente: a senha da ação é pedida uma vez só, a janelinha mostra a lista "
                 "quando o núcleo pede o nome e, com a Elisa, salva",
                 liberou and pilula and marcou and salvou and uma_vez and sem_lista and pediu and passos and salvo,
                 f"liberou {liberou}; pílula Gerente {pilula}; marcou {marcou}; Salvar {salvou}; a janelinha da ação "
                 f"sem o PedirGerente {uma_vez}; sem lista antes {sem_lista}; pediu o nome com a lista {pediu}; "
                 f"escolheu e digitou {passos}; salvo {salvo}")
    finally:
        rr.fechar()


def outras_janelinhas(loja, fotos, logs, conferir):
    """G1c, G1d e G1e (T023; parecer 116, M-3): acima de 8 gerentes, as outras janelinhas com a senha do gerente
    (Fiscal, troca de ambiente das notas fiscais e conferência da compra) também mostram a lista 'Seu nome' e aceitam a
    senha com o nome escolhido. Antes, o núcleo pedia o nome e a janelinha não tinha a lista: beco sem saída."""
    # G1c: Fiscal › Ligar.
    rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "fiscal"}, fotos, "t022_g1c_fiscal")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        d.esperar(rr, lambda x: d.tem_texto(x, "Desligado neste computador"), 30)
        t = t19.abrir_o_pedido(rr)
        abriu = t is not None and d.tem_texto(t, t19.PAINEL)
        sem_lista, pediu = senha_pede_o_nome(rr, "Senha do gerente") if abriu else (False, False)
        rr.foto("-1-pediu-o-nome")
        passos = com_o_nome(rr, "Senha do gerente") if pediu else False
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Ligado neste computador"), 30)
        rr.foto("-2-ligado")
        ligado = d.tem_texto(t, "Ligado neste computador") and contar(
            loja, "SELECT COUNT(*) FROM auditoria WHERE acao = 'fiscal.ligar'") == 1
        conferir("G1c", "Fiscal › Ligar: acima de 8 gerentes, a janelinha mostra a lista; com o nome, liga",
                 abriu and sem_lista and pediu and passos and ligado,
                 f"abriu {abriu}; sem lista antes {sem_lista}; pediu o nome com a lista {pediu}; escolheu e digitou "
                 f"{passos}; ligado e auditado {ligado}")
    finally:
        rr.fechar()

    # G1d: a troca de ambiente das notas fiscais (para a produção), sem impedimentos montados por fora.
    d._aux_nucleo.executar("estavel", "executar_por_fora", {
        "RUSTINHO_LOJA_TESTE": loja,
        "RUSTINHO_SQL": "INSERT OR REPLACE INTO config (chave, valor) VALUES ('fiscal_certificado_testado', '1'), "
                        "('fiscal_serie_nfce', '1'), ('fiscal_serie_nfe', '1'), ('fiscal_credenciado', '1');"})
    rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "fiscal"}, fotos, "t022_g1d_ambiente")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        d.esperar(rr, lambda x: d.tem_texto(x, "Trocar de ambiente"), 30)
        abriu = t19.clicar_visivel(rr, "Trocar de ambiente")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Ir para a produção"), 15)
        abriu = abriu and d.tem_texto(t, "Ir para a produção") and not d.tem_texto(t, "Ainda não dá para trocar")
        confirmou = d.clicar_abaixo(rr, "Para confirmar, digite PRODUÇÃO", 30)
        digitar_exato("PRODUÇÃO")
        confirmou = confirmou and campo_recebeu(rr, "PRODUÇÃO")
        sem_lista, pediu = senha_pede_o_nome(rr, "Senha do gerente", 30) if abriu else (False, False)
        rr.foto("-1-pediu-o-nome")
        # B5d (116 B-5): com o nome e a senha certa, o Esc durante a conferência fecha a janelinha sem trocar nada; ela
        # reabre limpa (a lista volta a aparecer só quando o núcleo pede o nome).
        desistiu = False
        if pediu:
            passos_d, fechou, vivo = desistir_com_o_nome(rr, "Senha do gerente", 30, "Ir para a produção")
            rr.foto("-1b-desistiu")
            nada = contar(loja, "SELECT COUNT(*) FROM auditoria WHERE acao LIKE 'fiscal.ambiente%'") == 0
            reabriu = t19.clicar_visivel(rr, "Trocar de ambiente")
            t = d.esperar(rr, lambda x: d.tem_texto(x, "Ir para a produção"), 15)
            reabriu = reabriu and d.tem_texto(t, "Ir para a produção") and not tem_geo(t, "gerenteEscolhido")
            d.clicar_abaixo(rr, "Para confirmar, digite PRODUÇÃO", 30)
            digitar_exato("PRODUÇÃO")
            _, pediu = senha_pede_o_nome(rr, "Senha do gerente", 30) if reabriu else (False, False)
            desistiu = passos_d and fechou and vivo and nada and reabriu
            conferir("B5d", "a troca de ambiente: o Esc durante 'Conferindo a senha…' fecha sem trocar, e reabre limpa",
                     desistiu, f"escolheu e digitou {passos_d}; fechou {fechou}; programa aberto {vivo}; nada auditado "
                     f"{nada}; reabriu sem a lista {reabriu}")
        else:
            conferir("B5d", "a troca de ambiente: o Esc durante a conferência", False,
                     "o pedido do nome não veio" if confirmou else "a confirmação PRODUÇÃO não chegou inteira ao campo")
        passos = com_o_nome(rr, "Senha do gerente", 30) if pediu else False
        fim = time.time() + 30
        while time.time() < fim and contar(loja, "SELECT COUNT(*) FROM auditoria WHERE acao LIKE 'fiscal.ambiente%'") == 0:
            time.sleep(0.5)
        rr.foto("-2-trocado")
        trocado = contar(loja, "SELECT COUNT(*) FROM auditoria WHERE acao LIKE 'fiscal.ambiente%'") == 1
        conferir("G1d", "a troca de ambiente: acima de 8 gerentes, a janelinha mostra a lista; com o nome, troca",
                 abriu and confirmou and sem_lista and pediu and passos and trocado,
                 f"abriu sem impedimento {abriu}; confirmação digitada {confirmou}; sem lista antes {sem_lista}; "
                 f"pediu o nome com a lista {pediu}; escolheu e digitou {passos}; trocado e auditado {trocado}")
    finally:
        rr.fechar()

    # G1e: a conferência da autorização da compra (a nota montada por fora, como no telas_compras_conferencia_t111).
    with open(EXEMPLO_XML, encoding="utf-8") as f:
        xml = f.read().replace("'", "''")
    d._aux_nucleo.executar("estavel", "executar_por_fora", {
        "RUSTINHO_LOJA_TESTE": loja,
        "RUSTINHO_SQL": f"""
            INSERT INTO pessoa (id, codigo, fornecedor, tipo, nome, criado_em, atualizado_em, dispositivo)
            VALUES ('pf-t023', 'F-T023', 1, 'J', 'Fornecedor T023', '2026-12-07T10:00:00Z', '2026-12-07T10:00:00Z',
                    'teste-t023');
            INSERT INTO compra (id, fornecedor_id, chave, numero, serie, emissao, natureza, total_produtos, total,
                                destinatario, xml, criado_em, dispositivo, xml_verificacao, xml_prova, autorizacao,
                                situacao)
            VALUES ('cp-t023', 'pf-t023', '{CHAVE_COMPRA}', '90001', '1', '2026-12-01', 'Venda', 10000, 10000,
                    '11444777000161', '{xml}', '2026-12-07T10:00:00Z', 'teste-t023', 'verificada',
                    '{{"tipo":"A1"}}', 'aguardando', 'rascunho');
            INSERT INTO compra_item (id, compra_id, ordem, codigo_fornecedor, descricao, unidade, quantidade,
                                     valor_produtos, acao)
            VALUES ('ci-t023', 'cp-t023', 1, 'F-01', 'Filtro de ar', 'UN', 1000, 10000, 'nova');"""})
    rr = u.Rustinho(loja, "TelaCompra", {"compraId": "cp-t023", "abrirConferenciaAoAbrir": True}, fotos,
                    "t022_g1e_compra")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Conferência no portal da NF-e")
                      or tem_exato(x, "Registrar conferência"), 30)
        if not d.tem_texto(t, "Conferência no portal da NF-e"):
            # A tela abriu sem a janelinha (a abertura pelo --abrir): o botão da própria compra a abre.
            t19.clicar_visivel(rr, "Registrar conferência")
            t = d.esperar(rr, lambda x: d.tem_texto(x, "Conferência no portal da NF-e"), 15)
        abriu = d.tem_texto(t, "Conferência no portal da NF-e")
        protocolo = d.clicar_abaixo(rr, "Protocolo de autorização", 30)
        d.digitar(PROTOCOLO_COMPRA)
        sem_lista, pediu = senha_pede_o_nome(rr, "Senha do gerente", 30) if abriu else (False, False)
        rr.foto("-1-pediu-o-nome")
        # B5e (116 B-5): o mesmo Esc na conferência da compra: nada registrado; a janelinha reabre pelo botão da compra.
        if pediu:
            passos_d, fechou, vivo = desistir_com_o_nome(rr, "Senha do gerente", 30, "Conferência no portal da NF-e")
            rr.foto("-1b-desistiu")
            nada = contar(loja, "SELECT COUNT(*) FROM compra WHERE id = 'cp-t023' AND autorizacao = 'aguardando'") == 1
            reabriu = t19.clicar_visivel(rr, "Registrar conferência")
            t = d.esperar(rr, lambda x: d.tem_texto(x, "Conferência no portal da NF-e"), 15)
            reabriu = reabriu and d.tem_texto(t, "Conferência no portal da NF-e") and not tem_geo(t, "gerenteEscolhido")
            d.clicar_abaixo(rr, "Protocolo de autorização", 30)
            d.base.xdo("key", "ctrl+a")
            d.digitar(PROTOCOLO_COMPRA)
            _, pediu = senha_pede_o_nome(rr, "Senha do gerente", 30) if reabriu else (False, False)
            conferir("B5e", "a conferência da compra: o Esc durante 'Conferindo a senha…' fecha sem registrar, e reabre "
                     "limpa", passos_d and fechou and vivo and nada and reabriu,
                     f"escolheu e digitou {passos_d}; fechou {fechou}; programa aberto {vivo}; nada registrado {nada}; "
                     f"reabriu sem a lista {reabriu}")
        else:
            conferir("B5e", "a conferência da compra: o Esc durante a conferência", False, "o pedido do nome não veio")
        passos = com_o_nome(rr, "Senha do gerente", 30) if pediu else False
        fim = time.time() + 30
        while time.time() < fim and contar(loja, "SELECT COUNT(*) FROM compra WHERE id = 'cp-t023' "
                                                 "AND autorizacao <> 'aguardando'") == 0:
            time.sleep(0.5)
        rr.foto("-2-conferida")
        conferida = contar(loja, "SELECT COUNT(*) FROM compra WHERE id = 'cp-t023' AND autorizacao <> 'aguardando'") == 1
        conferir("G1e", "a conferência da compra: acima de 8 gerentes, a janelinha mostra a lista; com o nome, registra",
                 abriu and protocolo and sem_lista and pediu and passos and conferida,
                 f"abriu {abriu}; protocolo digitado {protocolo}; sem lista antes {sem_lista}; pediu o nome com a lista "
                 f"{pediu}; escolheu e digitou {passos}; conferência gravada {conferida}")
    finally:
        rr.fechar()


def montar(pasta, mudancas):
    """A loja da Beta pelo núcleo, com a Ana com `mudancas` mudanças (nucleo/tests/estavel/main.rs)."""
    d._aux_nucleo.executar("estavel", "montar_loja_de_gerentes",
                           {"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_LOJA_MUDANCAS": str(mudancas)})


def ultima_mudanca(fotos, logs, conferir):
    """G2a e G2b: a conta da Ana com 1 mudança."""
    loja = tempfile.mkdtemp(prefix="rustinho-t022-g2-")
    montar(loja, 1)
    rr = u.Rustinho(loja, "TelaUsuarios", {"comecarNovo": True}, fotos, "t022_g2_ficha")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        d.esperar(rr, lambda x: d.tem_texto(x, "Como aparece na tela de entrada"), 30)
        t = d.esperar(rr, lambda x: tem_geo(x, "notaPodeCriar"), 10)
        pode = texto_de(t, "notaPodeCriar")
        nota_antes = tem_geo(t, "notaUltimaMudanca")
        rr.foto("-1-ficha")
        marcou = rr.clicar("Tornar gerente")
        t = d.esperar(rr, lambda x: tem_geo(x, "notaUltimaMudanca"), 10)
        rr.foto("-2-marcou")
        nota = texto_de(t, "notaUltimaMudanca")
        conferir("G2a", "com 1 mudança, a ficha diz que dá para criar 1 gerente e, ao marcar 'Tornar gerente', avisa "
                 "que é a última mudança",
                 marcou and pode == PODE_UM and not nota_antes and nota == ULTIMA,
                 f"'Tornar gerente' clicado {marcou}; notaPodeCriar {pode!r}; a nota antes de marcar {nota_antes}; "
                 f"depois {nota!r}")
    finally:
        rr.fechar()
    rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "loja"}, fotos, "t022_g2_configuracoes")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        d.esperar(rr, lambda x: d.tem_texto(x, "Trocar minha senha"), 30)
        t = d.esperar(rr, lambda x: tem_geo(x, "mudancasRestantes"), 10)
        rr.foto("-1-loja")
        nota = texto_de(t, "mudancasRestantes")
        conferir("G2b", "em Configurações › Loja, a nota das mudanças diz que é a última", nota == ULTIMA,
                 f"mudancasRestantes {nota!r}")
    finally:
        rr.fechar()


def sem_mudancas(fotos, logs, conferir):
    """G3: a conta da Ana sem mudanças."""
    loja = tempfile.mkdtemp(prefix="rustinho-t022-g3-")
    montar(loja, 0)
    rr = u.Rustinho(loja, "TelaUsuarios", {"comecarNovo": True}, fotos, "t022_g3_ficha")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        d.esperar(rr, lambda x: d.tem_texto(x, "Como aparece na tela de entrada"), 30)
        t = d.esperar(rr, lambda x: tem_geo(x, "notaPodeCriar"), 10)
        rr.foto("-1-ficha")
        tornar = tem_exato(t, "Tornar gerente")
        nota = texto_de(t, "notaPodeCriar")
        conferir("G3", "sem mudanças, 'Tornar gerente' some e a ficha diz o porquê (o texto do núcleo)",
                 not tornar and nota == TEXTO_SEM_MUDANCAS,
                 f"'Tornar gerente' à vista {tornar}; notaPodeCriar {nota!r}")
    finally:
        rr.fechar()
    # G3b (T023, §3.1 e §3.2 item 6): em Configurações › Loja, a nota das mudanças com 0 diz o que a conta ainda faz
    # (entrar e sair), numa frase só.
    rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "loja"}, fotos, "t022_g3_configuracoes")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        d.esperar(rr, lambda x: d.tem_texto(x, "Trocar minha senha"), 30)
        t = d.esperar(rr, lambda x: tem_geo(x, "mudancasRestantes"), 10)
        rr.foto("-1-loja")
        nota = texto_de(t, "mudancasRestantes")
        conferir("G3b", "em Configurações › Loja, com 0 mudanças, a nota diz que a conta continua entrando e ainda pode sair",
                 nota == SEM_MUDANCAS_CONFIG, f"mudancasRestantes {nota!r}")
    finally:
        rr.fechar()


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"Falta o programa {p}")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t022-")
    os.makedirs(fotos, exist_ok=True)
    d.base.exigir_isolamento(TELA)  # T023 (parecer 115, B-1)
    # Entre dois cadastros, a última janela fecha. Evita que a próxima encontre o Xvfb reiniciando.
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1920x1080x24") + ["-noreset"], stderr=subprocess.DEVNULL)
    time.sleep(1)
    resultados, logs = {}, []

    def conferir(codigo, nome, certo, detalhe=""):
        resultados[codigo] = (bool(certo), nome, detalhe)

    try:
        if xvfb.poll() is not None:
            sys.exit(f"Xvfb não abriu na tela {TELA}")
        for parte, codigos in ((nove_gerentes, ("G0", "G1a", "B5a", "G1b", "G1c", "G1d", "B5d", "G1e", "B5e", "G1f")),
                               (ultima_mudanca, ("G2a", "G2b")), (sem_mudancas, ("G3", "G3b"))):
            try:
                parte(fotos, logs, conferir)
            except Exception as e:  # noqa: BLE001  (a falha conta e o roteiro segue para a parte seguinte)
                for c in codigos:
                    if c not in resultados:
                        conferir(c, f"{parte.__name__} chegou ao fim", False, repr(e))
        erros = [e for caminho in logs for e in tema.erros_de_script(caminho)]
        conferir("G4", f"zero TypeError/ReferenceError em {len(logs)} registros", not erros, "; ".join(erros[:5]))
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
    sys.exit(1 if reprovado or len(resultados) != 15 else 0)


if __name__ == "__main__":
    main()
