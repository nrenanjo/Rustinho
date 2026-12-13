#!/usr/bin/env python3
"""016 T023 · N-53 e N-53b (R2.2; D35, D56, D57; T5-5 a T5-10): o cartão do código de recuperação (a imagem do
"Print"), conferido pelo plano do desenho e por sondas de pixel, sem OCR.

O build de teste do Rustinho (`cargo build -p rustinho --features build-de-teste`) tem o modo
`--teste-cartao-codigo <entrada.json> <saida.png> <plano.json>`: desenha o cartão com os dados da entrada e grava o
PNG e o plano (cada texto e peça: o retângulo, a linha de base, a cor, a fonte e o tamanho). O programa da loja não
tem esse modo nem o plano. Saídas do modo: 0 desenhou; 3 não abriu a entrada; 4 o desenhista recusou (nada gravado);
5 não gravou.

A entrada base ({codigo, matriz, loja, computador, geradoEm}) vem do teste `t023_entrada_do_cartao` do núcleo
(`nucleo/tests/cartao_t023.rs`), que monta a matriz do QR no nível Q como o `codigo_de_recuperacao_ver`. Daqui saem os
casos, trocando só a loja, o computador e a data:
  - curto: "Auto Peças Rustan" · "Caixa da Frente", 2026-12-09 14:05;
  - medio: nomes que encolhem sem cortar;
  - comprido: a loja E o computador com 80 letras, 2027-03-01 00:07 (o dia sem zero, MARÇO, 00:07);
  - so_a_loja_comprida: a loja com 80 letras e o computador curto (só a loja é cortada);
  - sem_computador: só a loja, sem o " · ";
  - so_o_computador_comprido: o computador com 80 letras e a loja curta (só o computador é cortado; revisão A-3);
  - loja_comprida_sem_computador: a loja com 80 letras e nenhum computador (L = 1180 inteiro; revisão A-3);
  - nomes_com_simbolos: acento solto, estrela, ideograma, emoji, quebra de linha e tabulação nos nomes; o cartão
    escreve só o que a fonte tem, sem quadradinhos (revisão A-4 e A-8);
  - loja_enorme: 5.600 letras; só as 200 primeiras entram no corte (revisão A-8).

O que reprova (✘):
  - os textos fixos do contrato §9, as linhas de base, os tamanhos, os centros e as cores do plano;
  - o código em 5 grupos de 4 do alfabeto, em 80 px, os 4 hífens à parte na cor de destaque;
  - os nomes: inteiros em 48 px; encolhidos sem corte; no mínimo de 32 px e cortados com "…" pela regra do contrato
    (L = 1180 − " · "; os dois em L/2, ou só o mais comprido), nunca com espaço antes do "…";
  - "GERADO EM <D> DE <MÊS> DE <AAAA> · <HH:MM>", com o dia sem zero;
  - a marca (D57): a logo no quadrado de 184 px no alto do arco, com a pérola lilás, a lua rosa e a borda dourada;
  - o QR: cada módulo no pixel, no lugar e no tamanho do contrato, no máximo 30% da largura, a legenda toda abaixo; e
    o `zbarimg` lê nele o código COM os hífens;
  - sondas de pixel: as cores do contrato no fundo, na moldura, no arco, na caixa, nos selos, no código, nos hífens,
    no título e nos textos;
  - as regiões do código, da caixa, do QR e dos selos iguais, pixel a pixel, às do caso curto (o nome não mexe nelas);
  - só as fontes embutidas; nada de "Print" nem "Anotei"; o PNG 2400 × 1500 com menos de 8 MiB;
  - os mesmos bytes ao desenhar de novo e com um fontconfig vazio;
  - a entrada inválida (código, matriz ou data fora do formato) sai com 4 e não grava nem o PNG nem o plano.

Também grava cada cartão em cinza (PGM) em `<saída>/pgm/`, para o `t023_n53_qr_do_cartao_lido` do núcleo ler o QR com
o rxing (N-53).

Sai com 0 (tudo certo), 1 (algo errado; também quando o programa não tem o modo de teste) ou 2 (inconclusivo: sem o
programa, sem a entrada ou sem o zbarimg; não conta como verde). Não abre tela nem porta: o modo de teste só desenha
numa imagem (offscreen).

    RUSTINHO_PROGRAMA=<rustinho do build de teste> RUSTINHO_T023_ENTRADA=<entrada.json> \\
        python3 app/testes/telas_t023_cartao.py [pasta de saída]
"""

import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib

MARCA = b"--teste-cartao-codigo"
LARGURA, ALTURA = 2400, 1500
TETO_DO_PNG = 8 * 1024 * 1024
ALFABETO = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
FONTES_PERMITIDAS = {"Cormorant Garamond Ajustada", "Edu NSW ACT Cursive", "JetBrains Mono"}
CENTRO_DO_ARCO, CENTRO_DA_DIREITA = 465, 1568

TEXTOS_FIXOS = {
    "rustinho": "RUSTINHO",
    "legenda_do_qr": "o mesmo código, em QR",
    "copia_da_loja": "CÓPIA DE SEGURANÇA DA LOJA",
    "titulo": "Código de recuperação",
    "legenda_do_codigo": "CÓDIGO DE RECUPERAÇÃO",
    "paragrafo_1": "Guarde num lugar seguro, longe do computador.",
    "paragrafo_2": "Se a senha de gerente for esquecida, ele permite",
    "paragrafo_3": "restaurar a cópia de segurança da loja.",
    "texto_confidencial": "CONFIDENCIAL",
    "texto_outra_vez": "ESTE CÓDIGO NÃO APARECE OUTRA VEZ",
}

# Contrato §9: (linha de base, tamanho em px, centro x da tinta ou None).
MEDIDAS = {
    "rustinho": (478, 32, CENTRO_DO_ARCO),
    "legenda_do_qr": (1150, 40, CENTRO_DO_ARCO),
    "copia_da_loja": (240, 32, CENTRO_DA_DIREITA),
    "titulo": (450, 96, CENTRO_DA_DIREITA),  # D58: Edu NSW ACT Cursive em 96 px
    "nomes": (550, None, CENTRO_DA_DIREITA),
    "legenda_do_codigo": (686, 28, CENTRO_DA_DIREITA),
    "codigo": (783, 80, None),
    "paragrafo_1": (932, 44, CENTRO_DA_DIREITA),
    "paragrafo_2": (998, 44, CENTRO_DA_DIREITA),
    "paragrafo_3": (1064, 44, CENTRO_DA_DIREITA),
    "texto_confidencial": (1190, 28, 951 + 354 / 2),
    "texto_outra_vez": (1190, 28, 1341 + 843 / 2),
    "gerado": (1302, 26, CENTRO_DA_DIREITA),
}

# Contrato §9: a cor de cada peça no plano.
CORES = {
    "rustinho": "#2d0a5c",
    "copia_da_loja": "#2d0a5c",
    "texto_outra_vez": "#2d0a5c",
    "titulo": "#42107a>#a8158f",
    "nomes": "#4e1a86",
    "loja": "#4e1a86",
    "computador": "#4e1a86",
    "legenda_do_codigo": "#6e3a9c",
    "caixa_do_codigo": "#d07fb9",
    "codigo": "#220845",
    "hifen_1": "#d40a92",
    "hifen_2": "#d40a92",
    "hifen_3": "#d40a92",
    "hifen_4": "#d40a92",
    "paragrafo_1": "#2e0c58",
    "paragrafo_2": "#2e0c58",
    "paragrafo_3": "#2e0c58",
    "legenda_do_qr": "#3f1470",
    "selo_confidencial": "#541a82",
    "texto_confidencial": "#fbf3ff",
    "selo_outra_vez": "#ac62bb",
    "gerado": "#4a1f7a",
    "qr": "#2a0a52",
}

# As regiões fixas do contrato §9 (x, y, largura, altura), com folga de 4 px para a borda suavizada.
REGIOES_FIXAS = {
    "caixa do código": (919, 611, 1298, 224),
    "selo CONFIDENCIAL": (947, 1139, 362, 78),
    "selo NÃO APARECE OUTRA VEZ": (1337, 1139, 851, 78),
}

LOJA_80 = ("Auto Peças Rustan Matriz e Filial do Centro " * 3)[:79] + "Z"
COMPUTADOR_80 = ("Computador do Balcão Principal da Loja " * 3)[:79] + "Y"
assert len(LOJA_80) == 80 and len(COMPUTADOR_80) == 80

# nome: (loja, computador, geradoEm, a linha GERADO EM esperada)
CASOS = {
    "curto": ("Auto Peças Rustan", "Caixa da Frente", "2026-12-09 14:05", "GERADO EM 9 DE DEZEMBRO DE 2026 · 14:05"),
    "medio": (
        "Auto Peças e Acessórios Rustan do Centro Velho",
        "Caixa da Frente do Balcão",
        "2026-01-31 23:59",
        "GERADO EM 31 DE JANEIRO DE 2026 · 23:59",
    ),
    "comprido": (LOJA_80, COMPUTADOR_80, "2027-03-01 00:07", "GERADO EM 1 DE MARÇO DE 2027 · 00:07"),
    # Em maiúsculas: as 80 letras minúsculas com "Caixa 2" cabem em 35 px (t023a), e o caso não chegava ao corte.
    "so_a_loja_comprida": (LOJA_80.upper(), "Caixa 2", "2028-02-29 08:30", "GERADO EM 29 DE FEVEREIRO DE 2028 · 08:30"),
    "sem_computador": ("Auto Peças Rustan", "", "2026-12-09 14:05", "GERADO EM 9 DE DEZEMBRO DE 2026 · 14:05"),
    # Revisão da T023, A-3: os dois ramos do corte que nenhum caso passava. O computador mais comprido que a loja (o
    # "senão" do wl >= wc) e a loja comprida sem computador (L = 1180 inteiro, sem o " · ").
    "so_o_computador_comprido": ("Loja 2", COMPUTADOR_80.upper(), "2029-07-04 09:00",
                                 "GERADO EM 4 DE JULHO DE 2029 · 09:00"),
    "loja_comprida_sem_computador": (LOJA_80.upper(), "", "2030-10-15 17:45", "GERADO EM 15 DE OUTUBRO DE 2030 · 17:45"),
    # Revisão da T023, A-4 e A-8: o "ç" com o acento solto (c + U+0327), uma estrela, um ideograma, um emoji, uma quebra
    # de linha e uma tabulação. A fonte dos nomes não tem a estrela, o ideograma, o emoji nem o acento solto: sem a
    # limpeza, eles saíam como quadradinhos.
    "nomes_com_simbolos": ("Auto Peças ★ Rustan 日本", "Caixa\n😀\t1", "2026-12-09 14:05",
                           "GERADO EM 9 DE DEZEMBRO DE 2026 · 14:05"),
    # A-8: um nome enorme (5.600 letras). Só as 200 primeiras entram no corte; o cartão sai cortado como os outros.
    "loja_enorme": ("Rustan " * 800, "Caixa 1", "2026-12-09 14:05", "GERADO EM 9 DE DEZEMBRO DE 2026 · 14:05"),
}
# O que o cartão escreve nos casos de nomes com o que a fonte não tem (os outros: os nomes sem espaço em volta).
NOMES_LIMPOS = {"nomes_com_simbolos": ("Auto Peças Rustan", "Caixa 1")}
# Quanto um corte pode desperdiçar: a última letra que não coube e o espaço tirado antes do "…" (em 32 px, menos de
# 45 px). Um corte que deixa a linha mais curta que isso cortou demais (A-3, o limite de baixo).
DESPERDICIO_MAXIMO = 45


def invalidas(base):
    """(rótulo, dados): entradas que o desenhista tem de recusar (contrato §9, "Entrada inválida")."""
    cod, m = base["codigo"], base["matriz"]
    n = len(m)
    trocado = m[0][:-1] + ("2" if m[0][-1] == "0" else "3")
    return [
        ("código em minúsculas", dict(base, codigo=cod.lower())),
        ("código sem os hífens", dict(base, codigo=cod.replace("-", ""))),
        ("código com espaço em volta", dict(base, codigo=" " + cod)),
        ("código com a letra I", dict(base, codigo="I" + cod[1:])),
        ("matriz não quadrada", dict(base, matriz=m[:-1])),
        ("matriz com linha curta", dict(base, matriz=[m[0][:-1]] + m[1:])),
        ("matriz com outro caractere", dict(base, matriz=[trocado] + m[1:])),
        ("matriz maior que 594", dict(base, matriz=["0" * 595] * 595)),
        ("matriz vazia", dict(base, matriz=[])),
        ("data sem o zero do dia", dict(base, geradoEm="2026-12-9 14:05")),
        ("data com o mês 13", dict(base, geradoEm="2027-13-01 10:00")),
        ("data 30 de fevereiro", dict(base, geradoEm="2027-02-30 10:00")),
        ("hora 24:00", dict(base, geradoEm="2027-02-28 24:00")),
        ("data com segundos", dict(base, geradoEm="2027-02-28 10:00:00")),
        # Revisão da T023, A-5: o "$" aceitava um "\n" no fim (as duas com "\n" reprovam antes do conserto). Os
        # algarismos arábicos são guarda: o \d do Qt sem UseUnicodePropertiesOption já os recusava.
        ("código com \\n no fim", dict(base, codigo=cod + "\n")),
        ("código com espaço no fim", dict(base, codigo=cod + " ")),
        ("data com \\n no fim", dict(base, geradoEm="2027-02-28 10:00\n")),
        ("data com algarismos arábicos", dict(base, geradoEm="٢٠٢٧-02-28 10:00")),
    ] + ([("matriz de " + str(n) + " com uma linha a mais", dict(base, matriz=m + [m[-1]]))] if n else [])


certos = 0
errados = 0
inconclusivo = False


def ok(nome, cond, detalhe=""):
    global certos, errados
    if cond:
        certos += 1
        print("✔ " + nome, flush=True)
    else:
        errados += 1
        print("✘ " + nome + (f": {detalhe}" if detalhe else ""), flush=True)
    return cond


def duvida(nome, detalhe):
    global inconclusivo
    inconclusivo = True
    print(f"? {nome}: {detalhe}", flush=True)


# ---- PNG ----


def ler_png(caminho):
    """(largura, altura, linhas RGB em bytes). Com o Pillow, se houver; senão, em Python puro."""
    try:
        from PIL import Image  # noqa: PLC0415

        with Image.open(caminho) as im:
            im = im.convert("RGB")
            larg, alt = im.size
            dados = im.tobytes()
        return larg, alt, [dados[y * larg * 3 : (y + 1) * larg * 3] for y in range(alt)]
    except ImportError:
        pass
    with open(caminho, "rb") as f:
        d = f.read()
    if d[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("não é PNG")
    pos, idat, larg, alt, tipo = 8, b"", 0, 0, 0
    while pos < len(d):
        (n,) = struct.unpack(">I", d[pos : pos + 4])
        t = d[pos + 4 : pos + 8]
        corpo = d[pos + 8 : pos + 8 + n]
        if t == b"IHDR":
            larg, alt, prof, tipo, _, _, entrelacado = struct.unpack(">IIBBBBB", corpo)
            if prof != 8 or tipo not in (2, 6) or entrelacado:
                raise ValueError(f"PNG fora do esperado: profundidade {prof}, tipo {tipo}")
        elif t == b"IDAT":
            idat += corpo
        pos += 12 + n
    bpp = 3 if tipo == 2 else 4
    bruto = zlib.decompress(idat)
    passo = larg * bpp
    linhas, antes, i = [], bytearray(passo), 0
    for _ in range(alt):
        f = bruto[i]
        cur = bytearray(bruto[i + 1 : i + 1 + passo])
        i += 1 + passo
        if f == 1:
            for x in range(bpp, passo):
                cur[x] = (cur[x] + cur[x - bpp]) & 255
        elif f == 2:
            for x in range(passo):
                cur[x] = (cur[x] + antes[x]) & 255
        elif f == 3:
            for x in range(passo):
                cur[x] = (cur[x] + (((cur[x - bpp] if x >= bpp else 0) + antes[x]) >> 1)) & 255
        elif f == 4:
            for x in range(passo):
                ea = cur[x - bpp] if x >= bpp else 0
                eb = antes[x]
                ec = antes[x - bpp] if x >= bpp else 0
                p = ea + eb - ec
                pa, pb, pc = abs(p - ea), abs(p - eb), abs(p - ec)
                cur[x] = (cur[x] + (ea if pa <= pb and pa <= pc else eb if pb <= pc else ec)) & 255
        antes = cur
        if bpp == 4:
            cur = bytearray(b for k in range(0, passo, 4) for b in cur[k : k + 3])
        linhas.append(bytes(cur))
    return larg, alt, linhas


def pixel(img, x, y):
    linha = img[2][int(y)]
    return tuple(linha[int(x) * 3 : int(x) * 3 + 3])


def perto(c, alvo, tol):
    return all(abs(a - b) <= tol for a, b in zip(c, alvo))


def hexa(h):
    return tuple(int(h[i : i + 2], 16) for i in (1, 3, 5))


def limitar(r):
    x, y, larg, alt = (int(round(v)) for v in r)
    x0, y0 = max(0, x), max(0, y)
    return x0, y0, min(LARGURA, x + larg) - x0, min(ALTURA, y + alt) - y0


def recorte(img, r):
    x, y, larg, alt = limitar(r)
    return b"".join(img[2][yy][x * 3 : (x + larg) * 3] for yy in range(y, y + alt))


def contar(img, r, cond):
    x, y, larg, alt = limitar(r)
    n = 0
    for yy in range(y, y + alt):
        linha = img[2][yy]
        for xx in range(x, x + larg):
            if cond(linha[xx * 3], linha[xx * 3 + 1], linha[xx * 3 + 2]):
                n += 1
    return n


def tem_cor(img, r, alvo, tol):
    """Quantos pixels da região têm a cor `alvo` (com a tolerância da borda suavizada)."""
    a = hexa(alvo)
    return contar(img, r, lambda rr, g, b: abs(rr - a[0]) <= tol and abs(g - a[1]) <= tol and abs(b - a[2]) <= tol)


def gravar_pgm(img, caminho):
    larg, alt, linhas = img
    cinza = bytearray(larg * alt)
    k = 0
    for linha in linhas:
        for x in range(0, larg * 3, 3):
            cinza[k] = (linha[x] * 299 + linha[x + 1] * 587 + linha[x + 2] * 114) // 1000
            k += 1
    with open(caminho, "wb") as f:
        f.write(b"P5\n%d %d\n255\n" % (larg, alt))
        f.write(bytes(cinza))


# ---- O programa ----


def desenhar(programa, entrada, png, plano, casa, fontconfig=None):
    amb = {
        "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
        "HOME": casa,
        "XDG_CONFIG_HOME": os.path.join(casa, "config"),
        "XDG_DATA_HOME": os.path.join(casa, "data"),
        "XDG_CACHE_HOME": os.path.join(casa, "cache"),
        "XDG_RUNTIME_DIR": casa,
        "QT_QPA_PLATFORM": "offscreen",
        "LANG": "C.UTF-8",
    }
    for v in ("LD_LIBRARY_PATH", "QT_PLUGIN_PATH", "QML_IMPORT_PATH", "QT_QPA_PLATFORM_PLUGIN_PATH"):
        if v in os.environ:
            amb[v] = os.environ[v]
    if fontconfig:
        amb["FONTCONFIG_FILE"] = fontconfig
        amb["FONTCONFIG_PATH"] = os.path.dirname(fontconfig)
    r = subprocess.run(
        [programa, "--teste-cartao-codigo", entrada, png, plano],
        env=amb,
        capture_output=True,
        text=True,
        timeout=180,
        stdin=subprocess.DEVNULL,
    )
    return r.returncode, (r.stdout + r.stderr).strip()


def ler_qr_zbarimg(png):
    """(estado, lido): "ok", "nada_lido" ou "sem_zbarimg"/"falhou" (inconclusivos). O lido não é impresso."""
    if not shutil.which("zbarimg"):
        return "sem_zbarimg", ""
    r = subprocess.run(["zbarimg", "--raw", "-q", png], capture_output=True, text=True, timeout=60)
    if r.returncode == 4:
        return "nada_lido", ""
    if r.returncode != 0:
        return "falhou", ""
    return "ok", r.stdout


def itens_por_id(plano):
    return {i["id"]: i for i in plano["itens"]}


def caixa(item):
    return (item["x"], item["y"], item["l"], item["a"])


def familia(item):
    f = item.get("fonte", "")
    if f.endswith(" itálico"):
        f = f[: -len(" itálico")]
    return f.rsplit(" ", 1)[0]


def gravar_json(caminho, dados):
    with open(caminho, "w", encoding="utf-8") as f:
        json.dump(dados, f, ensure_ascii=False)


def conferir_caso(nome, dados, plano, img, png):
    loja, computador, _, gerado = CASOS[nome]
    # A-4 e A-8: o que o cartão escreve dos nomes que têm o que a fonte não tem.
    loja, computador = NOMES_LIMPOS.get(nome, (loja.strip(), computador.strip()))
    codigo, matriz = dados["codigo"], dados["matriz"]
    it = itens_por_id(plano)
    print(f"[{nome}]", flush=True)
    tam = os.path.getsize(png)
    ok(f"{nome}: PNG abaixo de 8 MiB", tam < TETO_DO_PNG, f"{tam} bytes")
    ok(f"{nome}: o PNG tem 2400 × 1500", (img[0], img[1]) == (LARGURA, ALTURA), f"veio {img[0]} × {img[1]}")
    ok(f"{nome}: o plano diz 2400 × 1500", (plano["largura"], plano["altura"]) == (LARGURA, ALTURA))

    # Textos fixos, medidas e cores do contrato §9.
    for i, t in TEXTOS_FIXOS.items():
        ok(f"{nome}: o texto {i}", it.get(i, {}).get("texto") == t, f"veio {it.get(i, {}).get('texto')!r}")
    for i, (base, px, cx) in MEDIDAS.items():
        e = it.get(i)
        if not ok(f"{nome}: a peça {i} no plano", e is not None):
            continue
        ok(f"{nome}: {i} na base {base}", e.get("base") == base, f"veio {e.get('base')}")
        if px is not None:
            ok(f"{nome}: {i} em {px} px", e.get("px") == px, f"veio {e.get('px')}")
        if cx is not None:
            centro = e["x"] + e["l"] / 2
            ok(f"{nome}: {i} centrado em x {cx}", abs(centro - cx) <= 1.0, f"centro da tinta em {centro:.1f}")
    for i, c in CORES.items():
        if i == "computador" and not computador:
            continue
        ok(f"{nome}: {i} na cor {c}", it.get(i, {}).get("cor") == c, f"veio {it.get(i, {}).get('cor')!r}")
    ok(f"{nome}: GERADO EM com a data e a hora", it.get("gerado", {}).get("texto") == gerado,
       f"veio {it.get('gerado', {}).get('texto')!r}, esperado {gerado!r}")

    # O código: 5 grupos de 4 do alfabeto, 4 hífens à parte, JetBrains Mono, 80 px.
    c = it.get("codigo", {}).get("texto", "")
    grupos = c.split("-")
    ok(f"{nome}: o código em texto, em 5 grupos de 4 do alfabeto",
       c == codigo and len(grupos) == 5 and all(len(g) == 4 and all(ch in ALFABETO for ch in g) for g in grupos),
       "diferente da entrada ou fora do formato")
    ok(f"{nome}: os 4 hífens desenhados à parte", all(f"hifen_{k}" in it for k in range(1, 5)) and "hifen_5" not in it)
    ok(f"{nome}: o código na JetBrains Mono", familia(it.get("codigo", {})) == "JetBrains Mono",
       f"veio {it.get('codigo', {}).get('fonte')!r}")
    ok(f"{nome}: o código em 80 px", it.get("codigo", {}).get("px") == 80, f"veio {it.get('codigo', {}).get('px')}")
    ok(f"{nome}: o título na Edu NSW ACT Cursive (D58)", familia(it.get("titulo", {})) == "Edu NSW ACT Cursive",
       f"veio {it.get('titulo', {}).get('fonte')!r}")

    # A loja e o computador.
    n = it.get("nomes", {})
    lj, cp = it.get("loja", {}).get("texto"), it.get("computador", {}).get("texto")
    linha = n.get("texto", "")
    px = n.get("px", 0)
    if nome in ("curto", "sem_computador", "nomes_com_simbolos"):
        ok(f"{nome}: os nomes em 48 px", px == 48, f"veio {px}")
        ok(f"{nome}: a loja e o computador inteiros", lj == loja and cp == computador, f"veio {lj!r} e {cp!r}")
    elif nome == "medio":
        ok(f"{nome}: os nomes encolheram sem chegar ao corte", 32 <= px < 48, f"veio {px} px")
        ok(f"{nome}: a loja e o computador inteiros", lj == loja and cp == computador and "…" not in linha,
           f"veio {lj!r} e {cp!r}")
    else:
        ok(f"{nome}: os nomes no mínimo, 32 px", px == 32, f"veio {px}")
        cortados = {
            "comprido": [("loja", lj, loja), ("computador", cp, computador)],
            "so_o_computador_comprido": [("computador", cp, computador)],
        }.get(nome, [("loja", lj, loja)])
        for rotulo, v, real in cortados:
            ok(f"{nome}: {rotulo} cortada com '…' no fim, começo do nome de verdade",
               bool(v) and v.endswith("…") and len(v) < len(real) and real.startswith(v[:-1])
               and not v[:-1].endswith(" "),
               f"veio {v!r}")
        if nome == "so_a_loja_comprida":
            ok(f"{nome}: o computador curto inteiro", cp == computador, f"veio {cp!r}")
        if nome == "so_o_computador_comprido":
            ok(f"{nome}: a loja curta inteira", lj == loja, f"veio {lj!r}")
        if nome == "loja_comprida_sem_computador":
            ok(f"{nome}: sem computador e sem o ' · '", cp == "" and "·" not in linha, f"veio {cp!r}, {linha!r}")
        if nome == "comprido" and n and "loja" in it and "computador" in it:
            # L = 1180 − a largura de " · "; os dois nomes passam de L/2, então cada um fica com até L/2.
            sep = n["avanco"] - it["loja"]["avanco"] - it["computador"]["avanco"]
            meio = (1180 - sep) / 2
            ok(f"{nome}: loja e computador com até L/2 cada",
               it["loja"]["avanco"] <= meio + 0.01 and it["computador"]["avanco"] <= meio + 0.01,
               f"L/2 = {meio:.1f}; loja {it['loja']['avanco']:.1f}, computador {it['computador']['avanco']:.1f}")
            ok(f"{nome}: loja e computador sem cortar demais (cada um a menos de {DESPERDICIO_MAXIMO} px de L/2)",
               it["loja"]["avanco"] > meio - DESPERDICIO_MAXIMO and it["computador"]["avanco"] > meio - DESPERDICIO_MAXIMO,
               f"L/2 = {meio:.1f}; loja {it['loja']['avanco']:.1f}, computador {it['computador']['avanco']:.1f}")
        elif n:
            ok(f"{nome}: o corte não corta demais (a linha a menos de {DESPERDICIO_MAXIMO} px de 1180)",
               n.get("avanco", 0) > 1180 - DESPERDICIO_MAXIMO, f"avanço {n.get('avanco')}")
    esperado = lj if not cp else (cp if not lj else f"{lj} · {cp}")
    ok(f"{nome}: a linha dos nomes é loja · computador", linha == esperado, f"veio {linha!r}")
    if nome == "sem_computador":
        ok(f"{nome}: sem o ' · ' quando não há computador", "·" not in linha, f"veio {linha!r}")
    if n:
        ok(f"{nome}: a linha dos nomes cabe em 1180 px", 0 < n.get("avanco", -1) <= 1180, f"avanço {n.get('avanco')}")
        ok(f"{nome}: a linha dos nomes acima da caixa do código", n["y"] + n["a"] < 615, f"tinta até {n['y'] + n['a']}")

    # Fontes: só as embutidas; nada de botão; as peças.
    fontes = {familia(i) for i in plano["itens"] if i.get("fonte")}
    ok(f"{nome}: só as fontes embutidas", fontes <= FONTES_PERMITIDAS, f"veio {sorted(fontes)}")
    todos = " ".join(i.get("texto", "") for i in plano["itens"])
    ok(f"{nome}: sem botões no cartão", "Print" not in todos and "Anotei" not in todos)
    for p in ("marca", "qr", "caixa_do_codigo", "selo_confidencial", "selo_outra_vez"):
        ok(f"{nome}: a peça {p} desenhada", p in it)
    cx = it.get("caixa_do_codigo")
    ok(f"{nome}: a caixa do código em (923, 615, 1290, 216)", bool(cx) and caixa(cx) == (923, 615, 1290, 216),
       f"veio {caixa(cx) if cx else None}")
    cd = it.get("caixa_de_dentro")
    ok(f"{nome}: a caixa de dentro em (941, 633, 1254, 180)", bool(cd) and caixa(cd) == (941, 633, 1254, 180),
       f"veio {caixa(cd) if cd else None}")
    for sid, r in (("selo_confidencial", (951, 1143, 354, 70)), ("selo_outra_vez", (1341, 1143, 843, 70))):
        s = it.get(sid)
        ok(f"{nome}: {sid} em {r}", bool(s) and caixa(s) == r, f"veio {caixa(s) if s else None}")

    # O QR, módulo a módulo.
    q = it.get("qr")
    if q and matriz:
        m = int(q["texto"])
        lado = len(matriz)
        ok(f"{nome}: QR de {lado} módulos de ⌊594/{lado}⌋ px", m == 594 // lado and q["l"] == q["a"] == m * lado,
           f"módulo {m}, lado {q['l']}")
        ok(f"{nome}: o QR no máximo 30% da largura", q["l"] <= 0.30 * LARGURA, f"{q['l']} px")
        ok(f"{nome}: o QR centrado em (465, 813)",
           (q["x"], q["y"]) == (round(465 - m * lado / 2), round(813 - m * lado / 2)), f"veio ({q['x']}, {q['y']})")
        leg = it.get("legenda_do_qr")
        ok(f"{nome}: a legenda do QR fica toda abaixo do QR", bool(leg) and leg["y"] >= q["y"] + q["a"],
           f"legenda a partir de y {leg['y'] if leg else None}, QR até {q['y'] + q['a']}")
        erradas = 0
        escuro = hexa("#2a0a52")
        for yy, lin in enumerate(matriz):
            for xx, ch in enumerate(lin):
                cx_, cy_ = q["x"] + xx * m + m // 2, q["y"] + yy * m + m // 2
                cor = pixel(img, cx_, cy_)
                if not (perto(cor, escuro, 6) if ch == "1" else perto(cor, (255, 255, 255), 6)):
                    erradas += 1
        ok(f"{nome}: todos os módulos do QR batem com a matriz", erradas == 0, f"{erradas} de {lado * lado} errados")
    estado, lido = ler_qr_zbarimg(png)
    if estado in ("sem_zbarimg", "falhou"):
        duvida(f"{nome}: o QR lido pelo zbarimg", estado)
    else:
        ok(f"{nome}: o zbarimg lê no QR o código com os hífens", estado == "ok" and lido.strip() == codigo,
           "nada lido" if estado != "ok" else "lido diferente do código (não impresso)")

    # Sondas de pixel: as cores do contrato.
    se, meio_, idir = pixel(img, 20, 20), pixel(img, 1600, 110), pixel(img, 2380, 1480)
    ok(f"{nome}: o fundo lilás no canto de cima à esquerda", perto(se, hexa("#e2cafd"), 8), f"{se}")
    ok(f"{nome}: o fundo quase branco no meio do degradê", perto(meio_, hexa("#fff6fd"), 8), f"{meio_}")
    ok(f"{nome}: o fundo rosa no canto de baixo à direita", perto(idir, hexa("#fdd0f0"), 8), f"{idir}")
    mold = pixel(img, 39, 750)
    ok(f"{nome}: a moldura #c56cba", perto(mold, hexa("#c56cba"), 10), f"{mold}")
    borda_arco = pixel(img, 164, 900)
    ok(f"{nome}: a borda do arco #c766b6", perto(borda_arco, hexa("#c766b6"), 10), f"{borda_arco}")
    branco = pixel(img, 465, 1250)
    ok(f"{nome}: o arco branco", perto(branco, (255, 255, 255), 4), f"{branco}")
    div = tem_cor(img, (846, 180, 7, 1140), "#b490da", 30)
    ok(f"{nome}: a divisória pontilhada #b490da em x 849", div > 50, f"{div} px")
    bc = pixel(img, 922, 723)
    ok(f"{nome}: a borda da caixa do código #d07fb9", perto(bc, hexa("#d07fb9"), 12), f"{bc}")
    sc = pixel(img, 960, 1178)
    ok(f"{nome}: o selo CONFIDENCIAL cheio de roxo escuro", perto(sc, hexa("#541a82"), 12), f"{sc}")
    letra_clara = contar(img, (951, 1143, 354, 70), lambda r, g, b: r > 220 and g > 200 and b > 230)
    ok(f"{nome}: a letra clara no selo cheio", letra_clara > 300, f"{letra_clara} px")
    sv = pixel(img, 1340, 1178)
    ok(f"{nome}: a borda do selo vazado #ac62bb", perto(sv, hexa("#ac62bb"), 12), f"{sv}")
    tinta_vazado = contar(img, (1341, 1143, 843, 70), lambda r, g, b: r < 120 and g < 80 and b < 160)
    ok(f"{nome}: a letra escura no selo vazado", tinta_vazado > 800, f"{tinta_vazado} px")
    for k in range(1, 5):
        h = it.get(f"hifen_{k}")
        mag = tem_cor(img, caixa(h), "#d40a92", 14) if h else 0
        ok(f"{nome}: o hífen {k} em magenta #d40a92", mag > 20, f"{mag} px")
    cod = it.get("codigo")
    letras = contar(img, caixa(cod), lambda r, g, b: r < 70 and g < 40 and b < 110) if cod else 0
    ok(f"{nome}: as letras do código escuras", letras > 8000, f"{letras} px")
    exatas = tem_cor(img, caixa(cod), "#220845", 10) if cod else 0
    ok(f"{nome}: as letras do código em #220845", exatas > 2000, f"{exatas} px")
    for i in ("rustinho", "copia_da_loja", "legenda_do_codigo", "paragrafo_1", "legenda_do_qr", "texto_outra_vez"):
        e = it.get(i)
        achou = tem_cor(img, caixa(e), CORES[i], 24) if e else 0
        ok(f"{nome}: {i} pintado em {CORES[i]}", achou > 20, f"{achou} px")
    nm = it.get("nomes")
    achou = tem_cor(img, caixa(nm), "#4e1a86", 24) if nm else 0
    ok(f"{nome}: os nomes pintados em #4e1a86", achou > 20, f"{achou} px")
    t = it.get("titulo")
    if t:
        x, y, larg, alt = caixa(t)
        esq = tem_cor(img, (x, y, larg * 0.15, alt), "#42107a", 24)
        dir_ = tem_cor(img, (x + larg * 0.85, y, larg * 0.15, alt), "#a8158f", 24)
        ok(f"{nome}: o título em degradê #42107a → #a8158f", esq > 50 and dir_ > 50, f"{esq} e {dir_} px")
    roxo = contar(img, caixa(t), lambda r, g, b: r < 190 and g < 90 and b > 110) if t else 0
    ok(f"{nome}: o título em roxo", roxo > 3000, f"{roxo} px")
    ge = it.get("gerado")
    tinta_ge = contar(img, caixa(ge), lambda r, g, b: r < 120 and g < 70 and b < 160) if ge else 0
    ok(f"{nome}: o GERADO EM em roxo escuro", tinta_ge > 150, f"{tinta_ge} px")

    # A marca (D57): a logo num quadrado de 184 px no alto do arco, com as cores da própria imagem.
    mc = it.get("marca")
    ok(f"{nome}: a marca no alto do arco, 184 px", bool(mc) and caixa(mc) == (373, 248, 184, 184),
       f"veio {caixa(mc) if mc else None}")
    if mc:
        perola = pixel(img, 465 + 26, 340 - 9)
        ok(f"{nome}: a marca: a pérola lilás", perola[2] > perola[0] and min(perola) > 150 and perola[1] < 215,
           f"{perola}")
        lua = pixel(img, 465 - 70, 340 + 20)
        ok(f"{nome}: a marca: a lua rosa", lua[0] > 225 and lua[1] < 210 and lua[2] > 170, f"{lua}")
        ouro = contar(img, caixa(mc), lambda r, g, b: r > 190 and 130 < g < 190 and b < 130)
        ok(f"{nome}: a marca: a borda dourada da lua", ouro > 60, f"{ouro} px")


def main():
    saida = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-t023-")
    os.makedirs(os.path.join(saida, "pgm"), exist_ok=True)
    print(f"saída: {saida}")
    programa = os.environ.get("RUSTINHO_PROGRAMA", "")
    entrada = os.environ.get("RUSTINHO_T023_ENTRADA", "")
    if not programa or not os.path.isfile(programa):
        print(f"? INCONCLUSIVO: sem o programa (RUSTINHO_PROGRAMA={programa!r})")
        sys.exit(2)
    if not entrada or not os.path.isfile(entrada):
        print(f"? INCONCLUSIVO: sem a entrada do núcleo (RUSTINHO_T023_ENTRADA={entrada!r})")
        sys.exit(2)
    with open(programa, "rb") as f:
        tem_modo = MARCA in f.read()
    if not ok("o programa tem o modo de teste do cartão (--teste-cartao-codigo)", tem_modo,
              "não é o build de teste: nada foi aberto"):
        print(f"\n{certos} certo(s), {errados} errado(s)")
        sys.exit(1)
    with open(entrada, encoding="utf-8") as f:
        base = json.load(f)

    imagens, planos = {}, {}
    with tempfile.TemporaryDirectory(prefix="rustinho-t023-casa-") as casa:
        vazio = os.path.join(casa, "fontconfig", "vazio.conf")
        os.makedirs(os.path.dirname(vazio))
        with open(vazio, "w", encoding="utf-8") as f:
            f.write('<?xml version="1.0"?>\n<!DOCTYPE fontconfig SYSTEM "fonts.dtd">\n<fontconfig></fontconfig>\n')
        for nome, (loja, computador, gerado_em, _) in CASOS.items():
            dados = dict(base, loja=loja, computador=computador, geradoEm=gerado_em)
            ent = os.path.join(saida, f"entrada_{nome}.json")
            gravar_json(ent, dados)
            png, plano = os.path.join(saida, f"{nome}.png"), os.path.join(saida, f"plano_{nome}.json")
            for v in (png, plano):
                if os.path.exists(v):
                    os.remove(v)
            rc, msg = desenhar(programa, ent, png, plano, casa)
            if not ok(f"{nome}: o modo de teste desenhou", rc == 0 and os.path.isfile(png) and os.path.isfile(plano),
                      f"saída {rc}: {msg[-400:]}"):
                continue
            imagens[nome] = ler_png(png)
            with open(plano, encoding="utf-8") as f:
                planos[nome] = json.load(f)
            conferir_caso(nome, dados, planos[nome], imagens[nome], png)
            gravar_pgm(imagens[nome], os.path.join(saida, "pgm", f"{nome}.pgm"))
            if nome == "curto":
                # De novo, e com um fontconfig vazio (nenhuma fonte do sistema): os mesmos bytes.
                with open(png, "rb") as f:
                    bytes_curto = f.read()
                for rotulo, fc in (("de novo", None), ("com um fontconfig vazio", vazio)):
                    png2 = os.path.join(saida, "curto_" + rotulo.replace(" ", "_") + ".png")
                    rc2, msg2 = desenhar(programa, ent, png2, os.path.join(saida, "plano_repetido.json"), casa, fc)
                    iguais = False
                    if rc2 == 0 and os.path.isfile(png2):
                        with open(png2, "rb") as f:
                            iguais = f.read() == bytes_curto
                    ok(f"curto: os mesmos bytes ao desenhar {rotulo}", iguais, f"saída {rc2}: {msg2[-300:]}")

        # A entrada inválida: o desenhista recusa (saída 4) e nada é gravado.
        print("[inválidas]", flush=True)
        for rotulo, dados in invalidas(base):
            ent = os.path.join(saida, "entrada_invalida.json")
            gravar_json(ent, dados)
            png, plano = os.path.join(saida, "invalida.png"), os.path.join(saida, "plano_invalida.json")
            for v in (png, plano):
                if os.path.exists(v):
                    os.remove(v)
            rc, msg = desenhar(programa, ent, png, plano, casa)
            ok(f"inválida ({rotulo}): recusada sem gravar nada",
               rc == 4 and not os.path.exists(png) and not os.path.exists(plano),
               f"saída {rc}, PNG {'gravado' if os.path.exists(png) else 'ausente'}, "
               f"plano {'gravado' if os.path.exists(plano) else 'ausente'}")

    # As regiões fixas iguais às do caso curto (o nome comprido não mexe no código, no QR nem nos selos).
    if "curto" in imagens:
        regioes = dict(REGIOES_FIXAS)
        q = itens_por_id(planos["curto"]).get("qr")
        if q:
            regioes["QR"] = (q["x"] - 2, q["y"] - 2, q["l"] + 4, q["a"] + 4)
        for nome in CASOS:
            if nome == "curto" or nome not in imagens:
                continue
            for rotulo, r in regioes.items():
                ok(f"{nome}: {rotulo} igual ao caso curto", recorte(imagens[nome], r) == recorte(imagens["curto"], r))
            a, b = itens_por_id(planos[nome]), itens_por_id(planos["curto"])
            for p in ("qr", "caixa_do_codigo", "codigo", "selo_confidencial", "selo_outra_vez"):
                ok(f"{nome}: {p} no mesmo lugar e tamanho do caso curto",
                   p in a and p in b and caixa(a[p]) == caixa(b[p]) and a[p].get("px") == b[p].get("px"))
    ok(f"os {len(CASOS)} casos desenhados", len(imagens) == len(CASOS), f"só {len(imagens)}")

    print(f"\n{certos} certo(s), {errados} errado(s)" + (" e algo inconclusivo" if inconclusivo else ""))
    sys.exit(1 if errados else 2 if inconclusivo else 0)


if __name__ == "__main__":
    main()
