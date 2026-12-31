#!/usr/bin/env python3
"""Roteiro de tela da T060 (bug 21, BUG-20261121-K7QX): "Importar cadastros por XML" que não cabe na janela.

O proprietário viu (21/11/2026, Windows, 0.9.18-dev.3.3.1): com 475 notas, a prévia passava da altura da janelinha, o
botão Cadastrar ficava fora de alcance e cada aviso saía cortado no meio da frase. Causa (ImportarCadastros.qml): o
Painel limita a altura da janelinha à da janela, mas o miolo não rolava (um Item com um ColumnLayout, o Cadastrar no
fim) e os avisos usavam elide: Text.ElideMiddle.

Abre o Rustinho de verdade numa tela virtual (Xvfb) de 1920 × 1080, com notas em Downloads, lê a prévia numa janela
baixa e, com a janelinha aberta, muda o tamanho da janela por uma lista de tamanhos (o item 13 do §4 do briefing M).
Desde a 024 (T118) são três passos: os avisos ficam no passo da leitura, e o botão que leva adiante ali é o "Ver prévia"
(ou, sem nota nenhuma que sirva, o "Escolher outros arquivos"); o Cadastrar fica no passo da prévia, que só existe com
notas aceitas (RUSTINHO_XMLS). Por tamanho, pelas medidas do programa (--medir-toque):

  R1  o caso: a prévia leu as notas e mostra avisos (só no primeiro tamanho);
  R2  o botão que leva adiante fica INTEIRO dentro da janelinha e da janela (o retângulo de toque, não só o centro); com
      notas aceitas, o Cadastrar também, no passo da prévia;
  R3  os avisos mais largos que a linha vêm quebrados em mais linhas, e não cortados;
  R4  quando a janelinha está na altura máxima (o conteúdo não cabe), rolar o miolo leva ao último aviso e o
      botão continua inteiro à vista; quando cabe, todos os avisos já estão dentro da janelinha. Na 0.9.20 ela abre no
      vão: a altura máxima é a do vão que já vai até o fim da janela, com a seta em cima e a folga embaixo;
  R5  no alto, o título está dentro da janelinha ou na faixa reservada à seta.
  R7  em todo tamanho, a janelinha continua no vão: inteira nele, com a seta no canto, e o vão dentro da janela.
  R6  (no código, T077/AUD-X-1) o erro do Cadastrar e o aviso dos arquivos EXISTEM e ficam FORA do miolo que rola,
      entre ele e o Cadastrar: quem rolou até o fim e apertou o Cadastrar vê a recusa;
  R6b (no código, T038 da 016) o botão "Abrir a peça" da pendência com peça desativada não existe mais na
      janelinha, nem na aba das pendências que voltou a ela (024 T119): escolher uma peça desativada é recusado ali
      mesmo ("Reative a peça ou escolha outra"; no assistente, caso 6 de telas_importar_cadastros.py).

Os tamanhos são lógicos. No Qt, a escala de 125% e de 150% desenha a mesma tela numa janela lógica menor (ex.: 1366 ×
768 a 150% são 911 × 512 lógicos); por isso, os tamanhos de 125% e 150% entram como janelas lógicas desse tamanho. Não
é o mesmo que a escala real do Windows (o arredondamento e as fontes), que não é testada aqui.

As notas: sem RUSTINHO_XMLS, 12 notas de teste (assinadas pela PKI de teste; o programa de tela as recusa e cada uma
vira um aviso, no máximo 5 por tipo, importar.rs). Com RUSTINHO_XMLS=<.zip ou pasta>, uma CÓPIA desses arquivos vai
para o Downloads temporário (ex.: o xml's.zip do proprietário: notas reais, lidas numa loja descartável; nada sai do
computador e nada é gravado sem o Cadastrar, que este roteiro não aperta).

    python3 app/testes/telas_importar_cadastros_rolagem.py [pasta para as fotos]
    RUSTINHO_TELA=:86 RUSTINHO_PROGRAMA=/caminho/rustinho python3 app/testes/telas_importar_cadastros_rolagem.py
    RUSTINHO_XMLS="$HOME/Downloads/xml's.zip" python3 app/testes/telas_importar_cadastros_rolagem.py
    RUSTINHO_CADASTRAR=1 (com notas reais): no fim, aperta o Cadastrar e escreve as contagens do banco (CONTAGEM ...)
"""

import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09 as base  # noqa: E402
import telas_navegacao_guiada as nav  # noqa: E402
import telas_importar_cadastros as imp  # noqa: E402
from telas_d09 import PROGRAMA  # noqa: E402
import tela_virtual  # noqa: E402

base.TELA = os.environ.get("RUSTINHO_TELA", ":86")
nav.TELA = base.TELA
imp.TELA = base.TELA
TELA = base.TELA
NOTAS_DE_TESTE = 12
XMLS = os.environ.get("RUSTINHO_XMLS", "")
CADASTRAR = os.environ.get("RUSTINHO_CADASTRAR") == "1"
# (rótulo, largura, altura): o 1º é onde a prévia é lida (baixo, para o conteúdo não caber).
TAMANHOS = [
    ("800x480", 800, 480),
    ("1280x720", 1280, 720), ("1280x720 a 125%", 1024, 576), ("1280x720 a 150%", 853, 480),
    ("1366x768", 1366, 768), ("1366x768 a 125%", 1093, 614), ("1366x768 a 150%", 911, 512),
    ("1920x1080 (a tela toda)", 1920, 1080), ("1920x1080 a 125%", 1536, 864), ("1920x1080 a 150%", 1280, 720),
    # celular fora do escopo: dono, 30/12/2026
    ("de volta a 1366x768", 1366, 768),
]


QML_DO_IMPORTAR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "qml", "ImportarCadastros.qml")


def dentro_da_rolagem(caminho=QML_DO_IMPORTAR):
    """R6 e R6b, no texto do QML. Devolve (dentro, faltando_fora, abrir_a_peca):
    - dentro: o que devia ficar fora do miolo que rola (MioloDaJanelinha) e está dentro dele;
    - faltando_fora: o que devia existir entre o fim do miolo e o Cadastrar e não está lá (T038 da 016: antes o
      caso só olhava se NÃO estava dentro, e passaria em silêncio com o erro ou o aviso apagados da janelinha);
    - abrir_a_peca: o botão "Abrir a peça" (text: "Abrir a peça") ainda na janelinha, que a D22 tirou."""
    texto = open(caminho, encoding="utf-8").read()
    marca = texto.index('objectName: "rolagemDoImportar"')
    inicio = texto.rindex("MioloDaJanelinha {", 0, marca)
    prof, fim = 0, inicio
    for i in range(inicio, len(texto)):
        prof += {"{": 1, "}": -1}.get(texto[i], 0)
        if prof == 0 and texto[i] == "}":
            fim = i
            break
    miolo = texto[inicio:fim]
    cadastrar = texto.find('text: "Cadastrar"', fim)
    depois = texto[fim:cadastrar] if cadastrar >= 0 else ""
    dentro = [nome for nome in ("TextoErro", "painel.avisoArquivos") if nome in miolo]
    faltando_fora = [nome for nome in ("TextoErro {", "text: painel.avisoArquivos") if nome not in depois]
    if cadastrar < 0:
        faltando_fora.append('text: "Cadastrar" (depois do miolo)')
    aba = open(os.path.join(os.path.dirname(caminho), "PendenciasDaImportacao.qml"), encoding="utf-8").read()
    abrir_a_peca = 'text: "Abrir a peça"' in texto + aba
    return dentro, faltando_fora, abrir_a_peca


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), check=True)


def janela_id():
    for _ in range(150):
        s = subprocess.run(["xdotool", "search", "--onlyvisible", "--class", "rustinho"],
                           env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
        if s.stdout.split():
            return s.stdout.split()
        time.sleep(0.2)
    raise RuntimeError("INSTRUMENTAÇÃO: não achei a janela do Rustinho para mudar o tamanho")


def redimensionar(largura, altura):
    ids = janela_id()
    for j in ids:
        xdo("windowsize", j, str(largura), str(altura))
        xdo("windowmove", j, "0", "0")
    # Sem gerenciador de janelas, o teclado vai para onde está o ponteiro: ele tem de ficar dentro da janela (o centro
    # da tela virtual pode ficar fora de uma janela pequena, e o Ctrl+Shift+F12 dos textos não chegava).
    xdo("mousemove", str(largura // 2), str(altura // 2))
    xdo("windowfocus", "--sync", ids[0])
    time.sleep(1.5)


def casa_com_as_notas(raiz):
    casa = tempfile.mkdtemp(prefix="casa-", dir=raiz)
    destino = os.path.join(casa, "Downloads")
    os.makedirs(destino)
    if XMLS:
        if os.path.isdir(XMLS):
            shutil.copytree(XMLS, os.path.join(destino, "notas"))
        else:
            shutil.copy(XMLS, os.path.join(destino, os.path.basename(XMLS)))
    else:
        for i in range(1, NOTAS_DE_TESTE + 1):
            shutil.copy(nav.EXEMPLO, os.path.join(destino, f"nota-de-teste-numero-{i:03d}.xml"))
    return casa


def geo(textos, nome):
    for _x, _y, t in textos:
        if t.startswith(f"GEO:{nome}:"):
            return tuple(float(v) for v in t.split(":", 2)[2].split(","))
    return None


def avisos(textos):
    """Os avisos da prévia: [(x, y, largura, altura, largura natural, altura desenhada, texto)]."""
    out = []
    for _x, _y, t in textos:
        if not t.startswith("RET:"):
            continue
        partes = t.split("|", 3)
        texto = partes[-1]
        # O despejo atribui o texto ao miolo que o contém. A última
        # mensagem pode ser a contagem dos arquivos que ficaram de fora.
        if len(partes) == 4 and partes[2] in ("QQuickText", "MioloDaJanelinha") and (
                (".xml" in texto.lower() and ":" in texto) or texto.startswith("Código ")
                or (texto.startswith("E mais ") and "ignorado" in texto)):
            v = [float(a) for a in t[4:].split("|")[0].split(",")]
            out.append((v[0], v[1], v[2], v[3], v[6], v[5], texto))
    return out


def fim_dos_avisos(lista, esperados):
    if not lista or [a[-1] for a in lista] != esperados:
        return None
    return lista[-1] if lista[-1][1] == max(a[1] for a in lista) else None


def toque(textos, nome):
    for _x, _y, t in textos:
        if t.startswith("TOQUE:") and t.split("|")[3] == nome:
            return tuple(float(v) for v in t.split("|")[4].split(","))
    return None


def ret_texto(textos, texto):
    for _x, _y, t in textos:
        if t.startswith("RET:") and t.split("|")[-1] == texto:
            return tuple(float(v) for v in t[4:].split("|")[0].split(",")[:4])
    return None


def inteiro_dentro(r, caixa, folga=0.5):
    x, y, w, h = r
    cx, cy, cw, ch = caixa
    return (min(w, h, cw, ch) > 0 and x >= cx - folga and y >= cy - folga
            and x + w <= cx + cw + folga and y + h <= cy + ch + folga)


def aviso_visivel(aviso, miolo, fundo, janela):
    return all(area is not None and inteiro_dentro(aviso[:4], area) for area in (miolo, fundo, janela))


def main():
    for p in ("Xvfb", "xdotool", "import", "convert"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-importar-rolagem-")
    os.makedirs(fotos, exist_ok=True)
    raiz = tempfile.mkdtemp(prefix="rustinho-importar-rolagem-")
    pasta = os.path.join(raiz, "loja")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1920x1080x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    certo = True

    def ok(nome, condicao, detalhe=""):
        nonlocal certo
        print(("✔ " if condicao else "✘ ") + nome + ("" if condicao else f" ({detalhe})"))
        certo &= bool(condicao)

    dentro, faltando_fora, abrir_a_peca = dentro_da_rolagem()
    ok("R6: o erro e o aviso dos arquivos existem e ficam fora do miolo que rola (acima do Cadastrar)",
       not dentro and not faltando_fora, f"dentro da rolagem: {dentro}; faltando entre o miolo e o Cadastrar: {faltando_fora}")
    ok("R6b: o \"Abrir a peça\" das pendências não existe mais na janelinha, nem na aba das pendências",
       not abrir_a_peca, "o botão text: \"Abrir a peça\" ainda está na janelinha")
    antes = os.environ.get("RUSTINHO_ARGS_TESTE")
    os.environ["RUSTINHO_ARGS_TESTE"] = ((antes or "") + " --medir-toque").strip()
    try:
        if xvfb.poll() is not None:
            sys.exit(f"Xvfb não abriu na tela {TELA}")
        base.montar_loja(pasta)
        imp.por_fora(pasta, "UPDATE config SET valor = '11444777000161' WHERE chave = 'loja_cnpj';")
        casa = casa_com_as_notas(raiz)
        r = nav.Rustinho(pasta, "TelaPecas", {}, fotos, "rolagem", casa)
        try:
            _rotulo0, l0, a0 = TAMANHOS[0]
            redimensionar(l0, a0)
            r.foto("-0-janela")
            r.entrar("Ana")
            if not r.clicar("Importar XML"):
                raise RuntimeError("INSTRUMENTAÇÃO: o Importar XML não apareceu")
            r.escolher_pasta()
            leu = r.esperar("arquivos ignorados", 600 if XMLS else 90) or r.esperar("notas lidas", 30)
            time.sleep(2.0)
            principal = "Ver prévia" if r.tem("Ver prévia") else "Escolher outros arquivos"
            for i, (rotulo, largura, altura) in enumerate(TAMANHOS):
                redimensionar(largura, altura)
                time.sleep(1.0)
                nome_foto = f"-{i + 1:02d}-{rotulo.replace(' ', '_').replace('%', 'pc').replace(',', '')}"
                f = r.foto(nome_foto)
                t = r.textos()
                fundo = geo(t, "fundoDaJanelinha")
                lista = avisos(t)
                janela = (0, 0, largura, altura)
                if i == 0:
                    esperados = [a[-1] for a in lista]
                    completa = len(lista) >= 1 if XMLS else (
                        len(lista) == 6 and lista[-1][-1].startswith("E mais 7 arquivos ignorados"))
                    ok(f"R1 o caso: a prévia leu as notas e mostra avisos ({len(lista)})",
                       leu and fundo is not None and completa, f"leu {leu}, janelinha {fundo}, foto {f}")
                if fundo is None:
                    ok(f"{rotulo}: a janelinha continua aberta", False, f"foto {f}")
                    continue
                ok(f"{rotulo}: R1 a sequência de avisos continua completa",
                   fim_dos_avisos(lista, esperados) is not None, f"{len(lista)} avisos; foto {f}")
                c = toque(t, principal)
                ok(f"{rotulo}: R2 o {principal} fica inteiro dentro da janelinha e da janela",
                   c is not None and inteiro_dentro(c, fundo) and inteiro_dentro(c, janela),
                   f"{principal} {c}; janelinha {fundo}; janela {largura} × {altura}; foto {f}")
                largos = [a for a in lista if a[4] > a[2] + 1]
                cortados = [a for a in largos if a[5] < 24]   # uma linha de 12 px tem uns 15 px
                ok(f"{rotulo}: R3 os avisos mais largos que a linha vêm quebrados ({len(largos)} largos)",
                   not cortados, f"{len(cortados)} numa linha só; exemplo {cortados[:1]}; foto {f}")
                titulo = ret_texto(t, "Importar cadastros por XML")
                _, seta = base.setas_da_tela(t)
                # Sem espaço ao lado do painel, a seta e o título ocupam a faixa de cima.
                if largura >= 800 and seta and fundo[0] < seta[0] + seta[2] + 16:
                    sx, sy, sw, sh = seta
                    faixa = (sx + sw + 8, sy, largura - 2 * sx - sw - 8, sh)
                    ok(f"{rotulo}: R5 título inteiro ao lado da seta e acima do conteúdo",
                       titulo and inteiro_dentro(titulo, faixa) and abs(titulo[0] - faixa[0]) <= 1
                       and abs(titulo[1] + titulo[3] / 2 - sy - sh / 2) <= 1 and sy + sh <= fundo[1],
                       f"título {titulo}, faixa {faixa}; foto {f}")
                else:
                    ok(f"{rotulo}: R5 no alto, o título fica dentro da janelinha",
                       titulo is not None and inteiro_dentro(titulo, fundo), f"título {titulo}; foto {f}")
                fora_do_vao = base.janelinha_no_vao(t)
                ok(f"{rotulo}: R7 a janelinha continua no vão, com a seta no canto", not fora_do_vao, f"{fora_do_vao}; foto {f}")
                # No máximo: o vão vai até o fim da janela, e o cartão ocupa tudo o que sobra embaixo da seta.
                vao = base.vao_da_tela(t)
                folga = 8 if largura < 700 else 16
                no_maximo = (vao is not None and vao["corte"] + vao["altura"] >= altura - 2
                             and fundo[1] + fundo[3] >= altura - folga - 2)
                miolo = geo(t, "rolagemDoImportar")
                if not no_maximo:
                    fora = [a for a in lista if not aviso_visivel(a, miolo, fundo, janela)]
                    ok(f"{rotulo}: R4 o conteúdo cabe: todos os avisos já estão dentro da janelinha",
                       bool(lista) and not fora, f"{len(fora)} fora; janelinha {fundo}; foto {f}")
                    continue
                if miolo is None or not lista:
                    ok(f"{rotulo}: R4 o conteúdo não cabe: rolar o miolo leva ao último aviso", False,
                       f"sem o miolo que rola (GEO:rolagemDoImportar) ou sem avisos: {miolo}; foto {f}")
                    continue
                mx, my, mw, mh = miolo
                xdo("mousemove", str(int(mx + mw / 2)), str(int(my + mh / 2)))
                for _ in range(120):
                    xdo("click", "5")
                    time.sleep(0.03)
                time.sleep(1.0)
                t2 = r.textos()
                miolo2 = geo(t2, "rolagemDoImportar")
                lista2 = avisos(t2)
                fim = fim_dos_avisos(lista2, esperados)
                c2 = toque(t2, principal)
                fundo2 = geo(t2, "fundoDaJanelinha")
                visto = fim is not None and aviso_visivel(fim, miolo2, fundo2, janela)
                f2 = r.foto(nome_foto + "-rolado")
                ok(f"{rotulo}: R4 o conteúdo não cabe: rolar o miolo leva ao último aviso, e o {principal} continua inteiro",
                   visto and c2 is not None and fundo2 is not None and inteiro_dentro(c2, fundo2),
                   f"último aviso {fim}; miolo {miolo2}; {principal} {c2}; foto {f2}")
                # de volta ao alto, para o próximo tamanho começar igual
                for _ in range(120):
                    xdo("click", "4")
                    time.sleep(0.03)
                time.sleep(0.8)
            if principal == "Ver prévia":
                r.clicar(principal)
                ok("a prévia abre no quadro", r.esperar("Toque numa linha para deixá-la de fora."), r.foto("-20-previa"))
                for rotulo, largura, altura in TAMANHOS:
                    redimensionar(largura, altura)
                    time.sleep(1.0)
                    t = r.textos()
                    fundo, c = geo(t, "fundoDaJanelinha"), toque(t, "Cadastrar")
                    ok(f"{rotulo}: R2 o Cadastrar fica inteiro dentro da janelinha e da janela",
                       fundo is not None and c is not None and inteiro_dentro(c, fundo)
                       and inteiro_dentro(c, (0, 0, largura, altura)), f"Cadastrar {c}; janelinha {fundo}")
            elif XMLS:
                ok("com notas de verdade, a prévia tem o que mostrar", False, "nenhuma nota aceita em RUSTINHO_XMLS")
            if CADASTRAR:
                # A comparação do que fica gravado (§4 do briefing M): aperta o Cadastrar e conta o que entrou no banco
                # da loja descartável. Quem compara as duas versões é quem roda (as contagens saem com o prefixo
                # CONTAGEM). Na janela de 1920 × 1080: é onde o programa de antes da T060 também mostra o Cadastrar
                # (em 1366 × 768, ele fica fora da janela), para a comparação valer nas duas versões.
                redimensionar(1920, 1080)
                time.sleep(1.0)
                t = r.textos()
                c = toque(t, "Cadastrar")
                if c is None or not inteiro_dentro(c, (0, 0, 1920, 1080)):
                    ok("CADASTRAR: o Cadastrar está à vista em 1920 × 1080", False, f"Cadastrar {c}")
                else:
                    xdo("mousemove", str(int(c[0] + c[2] / 2)), str(int(c[1] + c[3] / 2)), "click", "1")
                    fez = r.esperar("Cadastrados", 900)
                    r.foto("-99-cadastrado")
                    ok("CADASTRAR: a gravação terminou (aviso \"Cadastrados\")", fez, "sem o aviso")
                    for tabela in ("pessoa", "produto", "produto_fornecedor", "produto_gtin", "produto_codigo_antigo",
                                   "xml_pendencia_identificacao", "produto_preco"):
                        n = nav.banco(pasta, f"SELECT COUNT(*) FROM {tabela}")[0][0]
                        print(f"CONTAGEM {tabela} {n}")
                    for acao, n in nav.banco(pasta, "SELECT acao, COUNT(*) FROM auditoria GROUP BY acao ORDER BY acao"):
                        print(f"CONTAGEM auditoria.{acao} {n}")
            with open(r.saida, encoding="utf-8", errors="replace") as reg:
                erros = [linha.strip() for linha in reg if "TypeError" in linha or "ReferenceError" in linha]
            ok("nenhum TypeError/ReferenceError no registro", not erros, str(erros[:3]))
        finally:
            r.fechar()
    finally:
        if antes is None:
            os.environ.pop("RUSTINHO_ARGS_TESTE", None)
        else:
            os.environ["RUSTINHO_ARGS_TESTE"] = antes
        shutil.rmtree(raiz, ignore_errors=True)
        xvfb.terminate()
        xvfb.wait()
    print(f"\nfotos em {fotos}")
    sys.exit(0 if certo else 1)


if __name__ == "__main__":
    main()
