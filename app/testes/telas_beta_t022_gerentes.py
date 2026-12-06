#!/usr/bin/env python3
"""0.9.19 Beta, fase A (010, T022, P6; parecer 81, B-5; emenda do parecer 87, B-1): as telas dos gerentes que a T021
deixou sem prova de tela.

- G0: na loja criada pela tela, a Ana cria pela ficha um caixa (o Caio) e 8 gerentes: a loja fica com 9 gerentes
  ativos (`GERENTES_SEM_ESCOLHER = 8`, `nucleo/src/troca/protocolo4/acao.rs`).
- G1a (P5): o Caio (caixa) pede "Mexer nos usuários (senha do gerente)". A janelinha abre sem a lista; a senha certa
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
import telas_beta_t021_textos as t21  # noqa: E402  (a geometria dos itens com nome e o clique no meio deles)
import telas_dev2_protocolo4 as d  # noqa: E402  (os auxiliares do roteiro da Beta e a loja criada pela tela)

u, tema = d.u, d.tema
TELA = u.TELA
RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

CAIXA, SENHA_CAIXA = "Caio", "caio-caixa-26"
GERENTES = ["Davi", "Elisa", "Fabio", "Gina", "Hugo", "Iara", "Joana", "Lia"]
ESCOLHIDO = "Elisa"
BOTAO_MEXER = "Mexer nos usuários (senha do gerente)"
ULTIMA = "Esta é a última mudança desta conta. Depois dela, a conta só pode sair."
PODE_UM = "Você ainda pode criar 1 gerente."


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
    rr = u.Rustinho(loja, "TelaUsuarios", {}, fotos, f"t022_criar_{nome}")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        d.esperar(rr, lambda x: d.tem_texto(x, "Como aparece na tela de entrada"), 30)
        passos = [rr.clicar("Como aparece na tela de entrada")]
        d.digitar(nome)
        if gerente:
            passos.append(rr.clicar("Tornar gerente"))
            d.esperar(rr, lambda x: d.tem_texto(x, "Senha de um gerente (para confirmar)"), 10)
            passos.append(d.trazer_a_vista(rr, "Senha de gerente (pelo menos 4 caracteres)")
                          and rr.clicar("Senha de gerente (pelo menos 4 caracteres)"))
            d.digitar(senha)
            passos.append(rr.clicar("Repita a senha"))
            d.digitar(senha)
            passos.append(t21.clicar_no_meio(rr, "senhaDoGerenteQuePromoveCaixa"))
            d.digitar(d.base.SENHA["Ana"])
            passos.append(rr.clicar("Salvar"))
        else:
            passos.append(d.trazer_a_vista(rr, "Repita a senha") and rr.clicar("Pelo menos 4 caracteres"))
            d.digitar(senha)
            passos.append(rr.clicar("Repita a senha"))
            d.digitar(senha)
            d.base.xdo("key", "Return")
        sql = "SELECT COUNT(*) FROM usuario WHERE nome = ? AND ativo = 1 AND gerente = ?"
        fim = time.time() + 40
        while time.time() < fim and contar(loja, sql, nome, 1 if gerente else 0) == 0:
            time.sleep(0.5)
        gravado = contar(loja, sql, nome, 1 if gerente else 0) == 1
        if not gravado:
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
        d.digitar(senha_de(ESCOLHIDO))
        d.base.xdo("key", "Return")
        t = d.esperar(rr, lambda x: tem_geo(x, "gerenteEscolhido") and d.tem_texto(x, TEXTO_ESCOLHA), 30)
        rr.foto("-2-escolha")
        lista = tem_geo(t, "gerenteEscolhido")
        pediu = d.tem_texto(t, TEXTO_ESCOLHA)
        rotulo = tem_exato(t, "Seu nome")
        # Abre a lista (o ComboBox fica na parte de baixo da seleção) e lê os nomes.
        g = t21.geo(rr, "gerenteEscolhido")
        nomes = []
        if g:
            px, py = rr.ponto(g[0] + g[2] / 2, g[1] + g[3] - 20)
            d.base.xdo("mousemove", str(px), str(py), "click", "1")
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
        passos.append(d.clicar_abaixo(rr, "Senha do gerente", 40))
        d.digitar(senha_de(ESCOLHIDO))
        d.base.xdo("key", "Return")
        t = d.esperar(rr, lambda x: not tem_exato(x, "Liberar") and not tem_exato(x, BOTAO_MEXER)
                      and d.tem_texto(x, "Como aparece na tela de entrada"), 30)
        rr.foto("-4-aberta")
        aberta = (not tem_exato(t, "Liberar") and not tem_exato(t, BOTAO_MEXER)
                  and d.tem_texto(t, "Como aparece na tela de entrada"))
        conferir("G1b", f"escolher '{ESCOLHIDO}' na lista e digitar a senha dela abre a tela",
                 all(passos) and escolheu and mostrado and aberta,
                 f"passos {passos}; escolheu {escolheu}; o nome na seleção {mostrado}; a tela aberta {aberta}")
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
    rr = u.Rustinho(loja, "TelaUsuarios", {}, fotos, "t022_g2_ficha")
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
    rr = u.Rustinho(loja, "TelaUsuarios", {}, fotos, "t022_g3_ficha")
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


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"Falta o programa {p}")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t022-")
    os.makedirs(fotos, exist_ok=True)
    xvfb = subprocess.Popen(["Xvfb", TELA, "-screen", "0", "1920x1080x24"], stderr=subprocess.DEVNULL)
    time.sleep(1)
    resultados, logs = {}, []

    def conferir(codigo, nome, certo, detalhe=""):
        resultados[codigo] = (bool(certo), nome, detalhe)

    try:
        if xvfb.poll() is not None:
            sys.exit(f"Xvfb não abriu na tela {TELA}")
        for parte, codigos in ((nove_gerentes, ("G0", "G1a", "G1b")), (ultima_mudanca, ("G2a", "G2b")),
                               (sem_mudancas, ("G3",))):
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
    sys.exit(1 if reprovado or len(resultados) != 7 else 0)


if __name__ == "__main__":
    main()
