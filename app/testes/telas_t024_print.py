#!/usr/bin/env python3
"""0.9.20, 016 T024: o "Print" do código de recuperação na tela (D17, D18, D31; T-21, T-25, T-26, T-27, T-29).

Uma loja criada pela própria tela, como o RCOP do `telas_t024c_escp_rcop.py`. O build de teste responde ao diálogo
de salvar por `--teste-destino-salvar=<a>|<b>|…` (S-13): cada abertura do diálogo consome o próximo destino.
- P1 (T-21, M-66, M-69k): "cancelar" → nenhum arquivo novo em lugar nenhum dos vigiados, nenhum aviso, a janelinha
  continua aberta e o cartão não foi desenhado (`TESTE_PRINT:0|0`).
- P2 (T-27, M-69b): a pasta das cópias da loja (uma subpasta de `<dados>/backups`) → a frase das cópias, nada gravado
  ali, e o diálogo abre de novo (o próximo destino é consumido).
- P3 (T-27, M-69c): uma pasta "OneDrive" → a pergunta com "Escolher outro lugar" e "Salvar aqui mesmo assim", nada
  gravado ainda. "Escolher outro lugar" abre o diálogo de novo.
- P4 (T-25, D17): o destino comum → o PNG salvo, 0600, 2400 × 1500, o QR do PNG igual ao QR da tela, a frase "Imagem
  salva. Leve este arquivo para fora deste computador.", a janelinha continua aberta, o Print não guarda mais os dados
  (`TESTE_PRINT:1|0`), e nenhum arquivo irmão (o temporário do QSaveFile) ficou na pasta.
- P5 (T-27): "Salvar aqui mesmo assim" na pasta OneDrive → o PNG salvo lá.
- P6 (T-26): depois do "Anotei", nada do código nem dos dados do Print na janela (`TESTE_CODIGO_GUARDADO:0|0` e
  `TESTE_PRINT:2|0`).
- P7 (T-29, M-69f): o programa da loja (`RUSTINHO_PROGRAMA_LOJA`, montado sem o build de teste) com a mesma opção abre
  o diálogo de verdade (`TESTE_PRINT:-1|1|1`, com o diálogo visível, ou a janela "Salvar a imagem" na tela) e não
  grava no destino dado. Sem o programa da loja: INCONCLUSIVO.
- P8r (revisão 36, R2): o detector da matriz do P8 acha uma matriz de exemplo e não acha 0/1 sem localizadores.
- P8 (T-24, M-62): o programa roda com HOME, TMPDIR e XDG próprios. Do abrir ao "Anotei", nenhum PNG e nenhum
  arquivo com o código (com e sem hífens, lido no QR da tela) aparece neles, e o TMPDIR não muda do código na tela
  ao "Anotei" (um PNG criado lá e movido para o destino muda a data da pasta). Sem o código lido: INCONCLUSIVO.
  R2.8 (R4): os arquivos são lidos até o fim, contra a situação de antes de abrir, e de novo com o programa fechado; o
  que não deu para percorrer ou ler é INCONCLUSIVO (a prova da varredura está no `estatico_print_do_codigo.py`).
- P9 (revisão 32, achado 1; N-52): depois do Print, nem a saída do programa nem o registro da loja têm o código (com e
  sem hífens) ou a matriz do QR em texto. Sem o código lido ou com um arquivo ilegível: INCONCLUSIVO.
- P10 (revisão 32, achado 5; contrato §9): a gravação que falha (o destino dentro de um arquivo comum) mostra "Não deu
  para salvar a imagem aí. Escolha outro lugar.", nada é gravado, e o diálogo abre de novo; o Print seguinte grava.
- P11 (revisão 36, m4): o Esc na pergunta da nuvem desiste: nada gravado, a imagem sai da memória e a janelinha do
  código continua aberta.
- P12 (R2.8, achado 10): com o disco lento, a janela continua respondendo e mostra "Salvando a imagem…"; no fim, a frase
  de salvo.
- P13 (R2.8): fechar o Rustinho no meio da gravação espera o cartão acabar: o PNG fica inteiro, sem pedaço ao lado.

Nada imprime o código: só formas e tamanhos. Os PNG salvos ficam numa pasta temporária apagada no fim.

Saída: 0 aprovado; 1 alguma conferência reprovou; 2 inconclusivo (nunca conta como aprovado).

Uso (isolado da rede, pelo executor ou pelo rodar_isolado.sh; Xvfb, xdotool, ImageMagick, zbarimg e Pillow):
    RUSTINHO_PROGRAMA=/caminho/rustinho [RUSTINHO_PROGRAMA_LOJA=/caminho/rustinho-da-loja] \
        python3 app/testes/telas_t024_print.py [pasta das fotos]
"""

import os
import re
import shlex
import shutil
import stat
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_t024c_escp_rcop as rc  # noqa: E402  (a loja pela tela, o QR da tela e o limpador)
import tela_virtual  # noqa: E402

d, u = rc.d, rc.u
TELA = u.TELA
OK, REPROVA, INCONCLUSIVO = rc.OK, rc.REPROVA, rc.INCONCLUSIVO

FRASE_COPIAS = ("Esta é a pasta das cópias de segurança. Guardar o código junto delas tira a proteção das cópias. "
                "Escolha outro lugar.")
FRASE_NUVEM = "Esta pasta é copiada para a internet (ou para outro computador). Quem entrar lá vê o código."
FRASE_SALVO = "Imagem salva. Leve este arquivo para fora deste computador."
FRASE_SALVANDO = "Salvando a imagem…"
FRASE_GRAVAR = "Não deu para salvar a imagem aí. Escolha outro lugar."
TITULO_DIALOGO = "Salvar a imagem"  # PrintDoCodigo.qml (dialogoSalvar) e contrato §9

resultados = {}


def conferir(codigo, nome, estado, detalhe=""):
    resultados[codigo] = (estado, nome, rc.limpar_texto(detalhe)[0])


def abrir_com_destinos(pasta, programa, destinos, loja, fotos, nome, ambiente=None):
    """O Rustinho com `--teste-destino-salvar=<destinos>` antes dos outros argumentos. A classe Rustinho dos testes só
    aceita um caminho de programa: ela recebe um script que faz `exec` do programa real (o `cmdline` conferido pelo
    `conferir_ambiente` é o do programa real, que vira o PROGRAMA esperado enquanto abre)."""
    # `ambiente`: variáveis só do programa (o HOME, o TMPDIR e os XDG do P8); o roteiro, o zbarimg e o import seguem
    # com as próprias.
    caminho = os.path.join(pasta, "rustinho-com-destino.sh")
    with open(caminho, "w") as f:
        f.write("#!/bin/sh\n")
        for k, v in (ambiente or {}).items():
            f.write(f"export {k}={shlex.quote(v)}\n")
        f.write("exec \"$RUSTINHO_T024_REAL\" \"--teste-destino-salvar=$RUSTINHO_T024_DESTINOS\" \"$@\"\n")
    os.chmod(caminho, 0o700)
    os.environ["RUSTINHO_T024_REAL"] = programa
    os.environ["RUSTINHO_T024_DESTINOS"] = destinos
    antes = (u.PROGRAMA, u.tema.PROGRAMA)
    u.PROGRAMA, u.tema.PROGRAMA = caminho, programa
    try:
        return u.Rustinho(loja, "TelaInicio", {}, fotos, nome)
    finally:
        u.PROGRAMA, u.tema.PROGRAMA = antes


def endereco(caminho):
    return "file://" + caminho


def print_do_despejo(t):
    """(desenhos, guarda os dados) de `TESTE_PRINT:<n>|<0/1>`; None se a linha não veio."""
    # Linhas TESTE_* ficam fora de rc.so_textos (e ela devolve tuplas (x, y, texto)): lê o despejo inteiro.
    for _, _, linha in t:
        if linha.startswith("TESTE_PRINT:"):
            n, g = linha.split(":", 1)[1].split("|")[:2]
            return int(n), g == "1"
    return None


def dialogo_aberto(t):
    """O 3º campo de `TESTE_PRINT:<n>|<g>|<diálogo aberto 0/1>` (revisão 36, R1); None se não veio."""
    for _, _, linha in t:
        if linha.startswith("TESTE_PRINT:"):
            partes = linha.split(":", 1)[1].split("|")
            return partes[2] == "1" if len(partes) > 2 else None
    return None


def guardado(t):
    for _, _, linha in t:
        if linha.startswith("TESTE_CODIGO_GUARDADO:"):
            return linha.split(":", 1)[1]
    return None


# R2.8 (R4): o que a varredura não conseguiu percorrer, consultar ou ler (só o caminho). Com algo aqui, o P8 fica
# inconclusivo: antes, uma pasta ilegível só sumia da conta.
nao_lidos = set()


def anotar_nao_lido(erro):
    # O arquivo que sumiu no meio da varredura (o -journal do banco, por exemplo) não é uma falha de leitura.
    if not isinstance(erro, FileNotFoundError):
        nao_lidos.add(f"{erro.filename} ({type(erro).__name__})")


def arquivos(pastas):
    """Todos os arquivos (caminho → (tamanho, mtime)) debaixo das pastas vigiadas. O que falha vai a `nao_lidos`."""
    vistos = {}
    for p in pastas:
        for raiz, _, nomes in os.walk(p, onerror=anotar_nao_lido):
            for n in nomes:
                c = os.path.join(raiz, n)
                try:
                    s = os.stat(c)
                except OSError as erro:
                    anotar_nao_lido(erro)
                    continue
                vistos[c] = (s.st_size, s.st_mtime_ns)
    return vistos


def novos(antes, depois):
    return sorted(c for c in depois if antes.get(c) != depois[c])


def estado_da_pasta(pasta):
    """(data da pasta em ns, nomes de dentro): muda quando um arquivo é criado ali, mesmo que movido depois."""
    return os.stat(pasta).st_mtime_ns, sorted(os.listdir(pasta))


def e_png(caminho):
    try:
        with open(caminho, "rb") as f:
            return f.read(8) == b"\x89PNG\r\n\x1a\n"
    except OSError as erro:
        anotar_nao_lido(erro)
        return False


BLOCO = 8 * 1024 * 1024
# O que passa de um bloco para o outro: cabe uma linha inteira da matriz (até 185 módulos) e o código em UTF-16, para o
# que cai na emenda de dois blocos também ser achado.
EMENDA = 4096


def blocos(caminho):
    """R2.8 (R4): o arquivo inteiro, em blocos com emenda (antes só os primeiros 64 MiB eram lidos)."""
    resto = b""
    with open(caminho, "rb") as f:
        while pedaco := f.read(BLOCO):
            dados = resto + pedaco
            yield dados
            resto = dados[-EMENDA:]


def codigo_nos_bytes(dados, codigo):
    formas = {codigo, codigo.replace("-", "")}
    return any(forma.encode(c) in dados for forma in formas for c in ("utf-8", "utf-16-le"))


def tem_o_codigo(caminho, codigo):
    """O código (com e sem hífens; UTF-8 e UTF-16) ou a matriz do QR em texto no conteúdo do arquivo. None se não deu
    para ler (revisão 32, achado 9: ilegível não conta como limpo). Nada é impresso."""
    try:
        return any(codigo_nos_bytes(b, codigo) or parece_matriz(b.decode("latin-1")) for b in blocos(caminho))
    except FileNotFoundError:
        return False  # apagado no meio da varredura
    except OSError:
        return None


# A linha de cima (e a de baixo, e a primeira coluna) de toda matriz de QR tem os dois localizadores: 7 módulos
# escuros, o separador e os dados, e mais 7 escuros (n ≥ 21). Uma sequência de 0/1 sem isso não é a matriz: num
# arquivo binário (o banco da loja, por exemplo) aparecem bytes "0" e "1" seguidos que não vêm do QR.
LOCALIZADORES = re.compile(r"1111111[01]{7,}1111111")


def parece_matriz(texto):
    return any(LOCALIZADORES.search(s) for s in rc.MATRIZ_EM_TEXTO.findall(texto))


def conferir_detector_da_matriz():
    """P8r (revisão 36, R2): o detector do P8 acha uma matriz de 21 × 21 escrita como texto (as linhas juntas, a de
    cima com os dois localizadores) e não acha uma sequência de 0/1 sem localizadores. Um padrão quebrado (que não casa
    nada) deixaria o P8 verde com a matriz vazada: aqui ele reprova."""
    cima = "1111111" + "0" + "10101" + "0" + "1111111"
    matriz = cima + "1000001" + "0" * 7 + "1000001" + "0101010" * 3 * 19
    problemas = []
    if not parece_matriz(matriz):
        problemas.append("não achou a matriz de exemplo")
    if parece_matriz("01" * 300):
        problemas.append("achou matriz numa sequência sem localizadores")
    conferir("P8r", "o detector da matriz do P8 funciona", REPROVA if problemas else OK, "; ".join(problemas))


def varrer(inicio, inicio_da_loja, pessoais, loja, tmp, codigo):
    """P8: (problemas, inconclusivos, quantos arquivos) da situação de agora contra a de antes de o programa abrir. Os
    arquivos novos ou mudados no HOME/TMPDIR/cache, e a pasta da loja inteira, sem PNG e sem o código. Sem o `codigo` (o
    QR não foi lido na tela), só os PNG são conferidos, e o resultado é inconclusivo."""
    nao_lidos.clear()
    problemas, inconclusivo = [], []
    mudados = novos(inicio, arquivos(pessoais))
    pngs = [c for c in mudados if e_png(c)]
    if pngs:
        problemas.append(f"{len(pngs)} PNG no HOME/TMPDIR/cache do programa")
    da_loja = arquivos([loja])
    pngs_loja = [c for c in novos(inicio_da_loja, da_loja) if e_png(c)]
    if pngs_loja:
        problemas.append(f"{len(pngs_loja)} PNG novo(s) ou mudado(s) na pasta da loja")
    if codigo:
        # Revisão 32, achado 9: também a pasta de dados da loja (o banco e o registro), e o ilegível é inconclusivo.
        vistos = {c: tem_o_codigo(c, codigo) for c in mudados + sorted(da_loja)}
        com_codigo = [c for c, v in vistos.items() if v]
        ilegiveis = [c for c, v in vistos.items() if v is None]
        for c in com_codigo:  # o caminho e a forma achada, nunca o conteúdo
            print(f"MEDIDA P8 achado: {os.path.relpath(c, tmp)} ({os.path.getsize(c)} bytes): {qual_forma(c, codigo)}",
                  flush=True)
        if com_codigo:
            problemas.append(f"{len(com_codigo)} arquivo(s) com o código ou a matriz no HOME/TMPDIR/cache do programa "
                             "ou na pasta da loja")
        if ilegiveis:
            inconclusivo.append(f"{len(ilegiveis)} arquivo(s) que não deu para ler")
    if nao_lidos:
        inconclusivo.append(f"{len(nao_lidos)} pasta(s) ou arquivo(s) que não deu para percorrer")
    return problemas, inconclusivo, len(mudados)


def texto_do_aviso(tx):
    """O texto como a tela o mostra; na linha ACESSIVEL:aviso:papel|título: texto, só o texto depois do título."""
    if tx.startswith("ACESSIVEL:"):
        nome = tx.split("|", 1)[1] if "|" in tx else ""
        return nome.split(": ", 1)[1] if ": " in nome else nome
    return tx


def qual_forma(caminho, codigo):
    """Para o diagnóstico do P8, sem imprimir o conteúdo: 'código' ou 'matriz' (o tamanho da maior sequência de 0/1)."""
    seqs = []
    try:
        for dados in blocos(caminho):
            if codigo_nos_bytes(dados, codigo):
                return "código"
            seqs += rc.MATRIZ_EM_TEXTO.findall(dados.decode("latin-1"))
    except OSError:
        return "ilegível"
    com_loc = sum(bool(LOCALIZADORES.search(s)) for s in seqs)
    partes = ", ".join(f"{len(s)} ({s.count('1')} uns)" for s in seqs[:8])
    return (f"sequências de 0/1: {len(seqs)} [{partes}]; com os localizadores do QR: {com_loc}"
            if seqs else "nenhuma sequência de 0/1")


def ler_qr_do_png(caminho):
    if not shutil.which("zbarimg"):
        return "sem_zbarimg", ""
    r = subprocess.run(["zbarimg", "--raw", "-q", caminho], capture_output=True, text=True, timeout=30)
    linhas = [ln.strip() for ln in r.stdout.splitlines() if ln.strip()]
    return ("ok", linhas[0]) if r.returncode == 0 and linhas else ("nada_lido", "")


def tamanho_do_png(caminho):
    try:
        from PIL import Image
    except ImportError:
        return None
    try:
        with Image.open(caminho, formats=["PNG"]) as im:
            im.verify()
        # verify confere os blocos e exige reabrir o arquivo para decodificar os pixels.
        with Image.open(caminho, formats=["PNG"]) as im:
            im.load()
            return im.size
    except (OSError, SyntaxError, ValueError):
        return "ausente ou inválido"


def esperar_texto(rr, texto, segundos=10):
    """True só se o texto apareceu dentro do prazo. `d.esperar` devolve os textos também quando o prazo acaba, e uma
    lista não vazia é verdadeira (revisão 36, R1): por isso o texto é conferido de novo no que voltou."""
    return bool(d.tem_texto(d.esperar(rr, lambda x: d.tem_texto(x, texto), segundos), texto))


def esperar_condicao(rr, condicao, segundos=10):
    """True só se a condição valeu dentro do prazo (a mesma correção do esperar_texto)."""
    return bool(condicao(d.esperar(rr, condicao, segundos)))


def janela_com_titulo(titulo, segundos=10):
    """True se alguma janela da tela de teste tem `titulo` no nome (o diálogo de salvar fica fora dos textos da
    janela principal)."""
    fim = time.time() + segundos
    while time.time() < fim:
        r = subprocess.run(["xdotool", "search", "--name", re.escape(titulo)], capture_output=True, text=True,
                           env={**os.environ, "DISPLAY": TELA})
        if r.returncode == 0 and r.stdout.strip():
            return True
        time.sleep(0.5)
    return False


def criar_loja(rr):
    d.preencher_primeira_loja(rr, "Loja do Print")
    def com_cartao(textos):
        return d.tem_texto(textos, "Código de recuperação") and rc.NOME_DO_CODIGO in u.geos(textos)
    t = d.esperar(rr, com_cartao, 40)
    return t if com_cartao(t) else []


def caso_teste(fotos, tmp):
    loja = os.path.join(tmp, "loja")
    os.makedirs(loja)
    copias = os.path.join(loja, "backups", "sub")
    os.makedirs(copias)
    comum = os.path.join(tmp, "Imagens")
    nuvem = os.path.join(tmp, "OneDrive", "Fotos")
    os.makedirs(comum)
    os.makedirs(nuvem)
    casa = os.path.join(tmp, "casa")
    os.makedirs(casa)
    # P8 (T-24, M-62): o programa com HOME, TMPDIR e XDG próprios, vigiados do abrir ao "Anotei".
    tmp_prog = os.path.join(tmp, "tmp_do_programa")
    os.makedirs(tmp_prog)
    ambiente = {"HOME": casa, "TMPDIR": tmp_prog, "XDG_CACHE_HOME": os.path.join(casa, ".cache"),
                "XDG_CONFIG_HOME": os.path.join(casa, ".config"),
                "XDG_DATA_HOME": os.path.join(casa, ".local", "share")}
    pessoais = [casa, tmp_prog]
    # R2.8 (R4): a situação de antes de o programa abrir, também na pasta da loja (um PNG feito enquanto o código nascia
    # entrava na fotografia inicial e passava).
    inicio, loja_inicio = arquivos(pessoais), arquivos([loja])
    # Vigiadas: os destinos (a pasta da loja muda sozinha, com o banco e o registro).
    vigiadas = [comum, os.path.join(tmp, "OneDrive"), copias, casa]
    destinos = "|".join(["cancelar",
                         endereco(os.path.join(copias, "Rustinho-c.png")),
                         endereco(os.path.join(nuvem, "Rustinho-n1.png")),
                         endereco(os.path.join(comum, "Rustinho-2026.png")),
                         endereco(os.path.join(nuvem, "Rustinho-n2.png"))])
    rr = None
    saida_do_programa, lido_tela = None, ""
    p8 = None
    try:
        rr = abrir_com_destinos(tmp, u.PROGRAMA, destinos, loja, fotos, "t024_print", ambiente)
        saida_do_programa = rr.saida
        if not criar_loja(rr):
            for c in ("P1", "P2", "P3", "P4", "P5", "P6", "P8"):
                conferir(c, "a janelinha do código", REPROVA, "não apareceu")
            return
        rr.redimensionar(1920, 1080)
        time.sleep(1.0)
        # Do código na tela ao "Anotei" só o Print grava: o TMPDIR do programa não pode nem mudar (um arquivo criado
        # e depois movido para o destino muda a data da pasta).
        tmp_estado = estado_da_pasta(tmp_prog)
        t = rr.textos()
        qr = u.geos(t).get(rc.NOME_DO_QR)
        estado_tela, lido_tela = rc.ler_qr(rr, qr) if qr else ("sem o QR na tela", "")

        # P1: cancelar.
        antes = arquivos(vigiadas)
        rr.clicar("Print")
        time.sleep(1.5)
        t = rr.textos()
        p = print_do_despejo(t)
        problemas = []
        if p != (0, False):
            problemas.append(f"TESTE_PRINT {p} (esperado 0 desenhos e sem dados)")
        if novos(antes, arquivos(vigiadas)):
            problemas.append(f"arquivos novos: {len(novos(antes, arquivos(vigiadas)))}")
        if any(d.tem_texto(t, f) for f in (FRASE_SALVO, FRASE_COPIAS, FRASE_NUVEM)):
            problemas.append("apareceu um aviso")
        if rc.NOME_DO_CODIGO not in u.geos(t):
            problemas.append("a janelinha fechou")
        conferir("P1", "cancelar: nada gravado, nada desenhado, sem aviso, a janelinha aberta",
                 REPROVA if problemas else OK, "; ".join(problemas))

        # P2 e P3: a pasta das cópias, e o diálogo abre de novo (consome o destino da nuvem).
        antes = arquivos(vigiadas)
        rr.clicar("Print")
        viu_copias = esperar_texto(rr, FRASE_COPIAS, 10)
        viu_nuvem = esperar_texto(rr, "Salvar aqui mesmo assim", 10)
        t = rr.textos()
        problemas = []
        if not viu_copias:
            problemas.append("sem a frase das cópias")
        if os.listdir(copias):
            problemas.append("gravou na pasta das cópias")
        if not viu_nuvem:
            problemas.append("o diálogo não abriu de novo (a pergunta da nuvem não veio)")
        conferir("P2", "a pasta das cópias recusa com a frase e o diálogo abre de novo",
                 REPROVA if problemas else OK, "; ".join(problemas))
        problemas = []
        if not (d.tem_texto(t, FRASE_NUVEM) and d.tem_texto(t, "Escolher outro lugar")
                and d.tem_texto(t, "Salvar aqui mesmo assim")):
            problemas.append("a pergunta da nuvem sem a frase ou sem os dois botões")
        if novos(antes, arquivos(vigiadas)):
            problemas.append("gravou antes da resposta")
        p = print_do_despejo(t)
        if p is None or p[0] != 0:
            problemas.append(f"desenhou antes da resposta ({p})")
        conferir("P3", "a nuvem pergunta antes de gravar", REPROVA if problemas else OK, "; ".join(problemas))

        # P4: "Escolher outro lugar" → o destino comum.
        rr.clicar("Escolher outro lugar")
        salvo = esperar_texto(rr, FRASE_SALVO, 15)
        t = rr.textos()
        png = os.path.join(comum, "Rustinho-2026.png")
        problemas, inconclusivo = [], []
        if not salvo:
            problemas.append("sem a frase de salvo")
        # T-26 (M-65): o aviso é a frase exata, sem o caminho nem o nome do arquivo.
        # O nome acessível do aviso é "título: texto" (Aviso.qml, T052/T-47): ali vale a parte depois do título.
        avisos = [texto_do_aviso(tx) for _, _, tx in rc.so_textos(t)
                  if d.base.simples(FRASE_SALVO) in d.base.simples(tx)]
        if any(d.base.simples(tx) != d.base.simples(FRASE_SALVO) for tx in avisos):
            problemas.append("o aviso de salvo não é a frase exata")
        if any(tmp in tx or "Rustinho-2026" in tx for _, _, tx in rc.so_textos(t)):
            problemas.append("o caminho ou o nome do arquivo na tela")
        if not os.path.isfile(png):
            problemas.append("o PNG não foi gravado")
        else:
            modo = stat.S_IMODE(os.stat(png).st_mode)
            if modo != 0o600:
                problemas.append(f"permissão {modo:o} (esperado 600)")
            tam = tamanho_do_png(png)
            if tam is None:
                inconclusivo.append("sem o Pillow para medir o PNG")
            elif tam != (2400, 1500):
                problemas.append(f"PNG de {tam} (esperado 2400 × 1500)")
            estado_png, lido_png = ler_qr_do_png(png)
            if estado_png == "sem_zbarimg" or estado_tela in ("sem_zbarimg", "sem_pillow"):
                inconclusivo.append("sem o zbarimg ou o Pillow para comparar os QR")
            elif estado_png != "ok" or estado_tela != "ok":
                problemas.append(f"QR não lido (PNG: {estado_png}; tela: {estado_tela})")
            elif rc.normalizar(lido_png) != rc.normalizar(lido_tela):
                problemas.append("o QR do PNG é diferente do QR da tela")
        sobras = [n for n in os.listdir(comum) if n != "Rustinho-2026.png"]
        if sobras:
            problemas.append(f"{len(sobras)} arquivo(s) irmão(s) na pasta")
        if os.listdir(nuvem):
            problemas.append("gravou na pasta da nuvem depois de \"Escolher outro lugar\"")
        if rc.NOME_DO_CODIGO not in u.geos(t):
            problemas.append("a janelinha fechou")
        p = print_do_despejo(t)
        if p != (1, False):
            problemas.append(f"TESTE_PRINT {p} (esperado 1 desenho e sem dados)")
        conferir("P4", "o PNG salvo: 0600, 2400 × 1500, o QR igual, a frase, a janelinha aberta",
                 REPROVA if problemas else INCONCLUSIVO if inconclusivo else OK,
                 "; ".join(problemas + inconclusivo))

        # P5: "Salvar aqui mesmo assim".
        time.sleep(5.5)  # o aviso de salvo sai antes do próximo
        rr.clicar("Print")
        veio = esperar_texto(rr, "Salvar aqui mesmo assim", 10)
        if veio:
            rr.clicar("Salvar aqui mesmo assim")
            esperar_texto(rr, FRASE_SALVO, 15)
        png2 = os.path.join(nuvem, "Rustinho-n2.png")
        problemas = []
        if not veio:
            problemas.append("a pergunta da nuvem não veio")
        if not os.path.isfile(png2):
            problemas.append("não gravou na pasta da nuvem")
        elif stat.S_IMODE(os.stat(png2).st_mode) != 0o600:
            problemas.append("permissão diferente de 600")
        conferir("P5", "\"Salvar aqui mesmo assim\" grava na nuvem", REPROVA if problemas else OK, "; ".join(problemas))

        # P6: o "Anotei" limpa tudo.
        rr.clicar("Anotei")
        time.sleep(1.5)
        t = rr.textos()
        p, g = print_do_despejo(t), guardado(t)
        conferir("P6", "depois do \"Anotei\", nada guardado", OK if g == "0|0" and p == (2, False) else REPROVA,
                 f"guardado {g}, print {p}")

        # P8 (T-24, M-62): no HOME, no TMPDIR e nos XDG do programa, nenhum PNG e nenhum arquivo com o código; o
        # TMPDIR igual do código na tela ao "Anotei".
        codigo = lido_tela if estado_tela == "ok" else ""
        p8 = [], []
        if estado_da_pasta(tmp_prog) != tmp_estado:
            p8[0].append("o TMPDIR do programa mudou durante o Print (um arquivo passou por lá)")
        if not codigo:
            p8[1].append(f"sem o código lido no QR da tela ({estado_tela}) para varrer o conteúdo")
        for lista, achados in zip(p8, varrer(inicio, loja_inicio, pessoais, loja, tmp, codigo)):
            lista += achados
    finally:
        if rr is not None:
            rr.fechar()
        if p8 is not None:
            # R2.8 (R4): de novo com o programa fechado (o que ele grava ao sair também conta).
            *depois, quantos = varrer(inicio, loja_inicio, pessoais, loja, tmp, codigo)
            for lista, achados in zip(p8, depois):
                lista += [a + ", depois de fechar" for a in achados if a not in lista]
            print(f"MEDIDA P8: {quantos} arquivo(s) novo(s) ou mudado(s) no HOME/TMPDIR/cache do programa", flush=True)
            conferir("P8", "nada do código nem do PNG fora do destino (HOME, TMPDIR e cache do programa)",
                     REPROVA if p8[0] else INCONCLUSIVO if p8[1] else OK,
                     "; ".join(p8[0] + p8[1]) or f"{quantos} arquivo(s) varrido(s)")
        if saida_do_programa is not None:
            registro_sem_codigo(saida_do_programa, loja, lido_tela)


def registro_sem_codigo(saida_do_programa, loja, lido):
    """P9 (N-52 depois do Print; revisão 32, achado 1): a saída do programa (stdout e stderr) e o `registro/` da loja,
    lidos depois de fechar e ANTES do limpador da pasta das fotos, não têm token com a forma do código, nem o código
    exato lido no QR da tela, nem a matriz em texto. Sem o código lido, a forma e a matriz ainda reprovam; só o exato
    fica de fora (e o resultado é INCONCLUSIVO)."""
    exato = rc.normalizar(lido) if lido else ""
    caminhos = [saida_do_programa]
    for raiz, _, nomes in os.walk(os.path.join(loja, "registro")):
        caminhos += [os.path.join(raiz, n) for n in nomes]
    achados, ilegiveis = [], []
    for caminho in caminhos:
        try:
            with open(caminho, encoding="utf-8", errors="replace") as f:
                n = e = m = 0
                for linha in f:
                    n += rc.trechos_de_codigo(linha)
                    e += rc.tem_exato(linha, exato)
                    m += bool(rc.MATRIZ_EM_TEXTO.search(linha))
        except OSError as erro:
            ilegiveis.append(f"{os.path.basename(caminho)} ({type(erro).__name__})")
            continue
        if n or e or m:
            achados.append(f"{os.path.basename(caminho)}: forma {n}, exato {e}, matriz {m}")
    if achados:
        estado, detalhe = REPROVA, "; ".join(achados)
    elif ilegiveis:
        estado, detalhe = INCONCLUSIVO, "não li: " + ", ".join(ilegiveis)
    elif not exato:
        estado, detalhe = INCONCLUSIVO, "sem o código lido no QR da tela (só a forma e a matriz conferidas)"
    else:
        estado, detalhe = OK, f"{len(caminhos)} arquivo(s) varrido(s)"
    conferir("P9", "a saída do programa e o registro da loja, depois do Print, sem o código nem a matriz", estado,
             detalhe)


def caso_erro(fotos, tmp):
    """P10 (revisão 32, achado 5; contrato §9 "Depois"): a gravação que falha mostra "Não deu para salvar a imagem aí.
    Escolha outro lugar." e o diálogo abre de novo (consome o próximo destino, "cancelar"); o Print seguinte grava no
    lugar bom. O lugar ruim fica dentro de um arquivo comum (a pasta não existe): falha até para o root do namespace,
    ao contrário de uma pasta sem permissão."""
    loja = os.path.join(tmp, "loja3")
    os.makedirs(loja)
    bom = os.path.join(tmp, "Bom")
    os.makedirs(bom)
    arquivo_comum = os.path.join(tmp, "nao-e-pasta.txt")
    with open(arquivo_comum, "w") as f:
        f.write("arquivo comum\n")
    antes_do_comum = os.stat(arquivo_comum)
    png_bom = os.path.join(bom, "Rustinho-bom.png")
    destinos = "|".join([endereco(os.path.join(arquivo_comum, "Rustinho-ruim.png")), "cancelar", endereco(png_bom)])
    rr = None
    try:
        rr = abrir_com_destinos(tmp, u.PROGRAMA, destinos, loja, fotos, "t024_print_erro")
        if not criar_loja(rr):
            conferir("P10", "a gravação que falha pede outro lugar", REPROVA, "a janelinha do código não apareceu")
            return
        rr.redimensionar(1920, 1080)
        time.sleep(1.0)
        problemas = []
        rr.clicar("Print")
        viu_erro = esperar_texto(rr, FRASE_GRAVAR, 10)
        quando_erro = time.time()
        time.sleep(1.0)
        t = rr.textos()
        p = print_do_despejo(t)
        if not viu_erro:
            problemas.append("sem a frase \"Escolha outro lugar\"")
        if p is None or p[0] != 1 or p[1]:
            problemas.append(f"TESTE_PRINT {p} depois da falha (esperado 1 desenho e sem dados: o diálogo reaberto "
                             "consumiu o \"cancelar\")")
        if os.listdir(bom):
            problemas.append("gravou no lugar bom antes da hora")
        depois_do_comum = os.stat(arquivo_comum)
        if (depois_do_comum.st_size, depois_do_comum.st_mtime_ns) != (antes_do_comum.st_size,
                                                                       antes_do_comum.st_mtime_ns):
            problemas.append("o arquivo comum mudou")
        if rc.NOME_DO_CODIGO not in u.geos(t):
            problemas.append("a janelinha fechou depois da falha")
        # O diálogo reaberto consumiu o "cancelar"; o Print seguinte pega o lugar bom. Sem a reabertura, este Print
        # pegaria o "cancelar" e nada seria salvo.
        # t036 (14/12): a máquina de estados do aviso (contrato §12, Decisão 4a, T4-1): com o erro à vista há menos de
        # 5 s, o aviso novo vai para a fila e só aparece depois do toque no erro; com 5 s ou mais, toma o lugar do erro.
        # A pessoa leva esse tempo no diálogo; o teste espera os 5 s (mais a folga) antes do Print seguinte.
        falta = 5.5 - (time.time() - quando_erro)
        if falta > 0:
            time.sleep(falta)
        print(f"MEDIDA P10: o Print seguinte {time.time() - quando_erro:.1f} s depois de o erro aparecer", flush=True)
        rr.clicar("Print")
        salvo = esperar_texto(rr, FRASE_SALVO, 15)
        t = rr.textos()
        p = print_do_despejo(t)
        if not salvo:
            problemas.append("o Print seguinte não salvou (o diálogo não abriu de novo depois da falha?)")
        if not (os.path.isfile(png_bom) and e_png(png_bom)):
            problemas.append("o PNG não está no lugar bom")
        if sorted(os.listdir(bom)) != ["Rustinho-bom.png"]:
            problemas.append(f"{len(os.listdir(bom))} arquivo(s) no lugar bom (esperado só o PNG)")
        if p is None or p[0] != 2:
            problemas.append(f"TESTE_PRINT {p} no fim (esperado 2 desenhos)")
        conferir("P10", "a gravação que falha pede outro lugar e o diálogo abre de novo",
                 REPROVA if problemas else OK, "; ".join(problemas))
    finally:
        if rr is not None:
            rr.fechar()


def caso_esc_na_nuvem(fotos, tmp):
    """P11 (revisão 36, m4): na pergunta da nuvem, o Esc desiste. Nada é gravado, a imagem montada sai da memória
    (`TESTE_PRINT:<n>|0`) e a janelinha do código continua aberta."""
    loja = os.path.join(tmp, "loja4")
    os.makedirs(loja)
    # t036 (14/12): o nome da pasta é "OneDrive" (ou "OneDrive - Empresa"); "OneDrive-esc" não é a nuvem para o
    # programa (o print.rs: "um nome que só começa igual não é a nuvem"), e o teste gravava sem a pergunta.
    nuvem = os.path.join(tmp, "esc", "OneDrive", "Fotos")
    os.makedirs(nuvem)
    rr = None
    try:
        rr = abrir_com_destinos(tmp, u.PROGRAMA, endereco(os.path.join(nuvem, "Rustinho-esc.png")), loja, fotos,
                                "t024_print_esc")
        if not criar_loja(rr):
            conferir("P11", "o Esc na pergunta da nuvem limpa", REPROVA, "a janelinha do código não apareceu")
            return
        rr.redimensionar(1920, 1080)
        time.sleep(1.0)
        problemas = []
        rr.clicar("Print")
        viu = esperar_texto(rr, "Salvar aqui mesmo assim", 10)
        p_antes = print_do_despejo(rr.textos())
        if not viu:
            problemas.append("a pergunta da nuvem não veio")
        elif p_antes is None or not p_antes[1]:
            problemas.append(f"TESTE_PRINT {p_antes} com a pergunta aberta (esperado os dados guardados)")
        d.base.xdo("key", "Escape")
        fechou = esperar_condicao(rr, lambda x: not d.tem_texto(x, "Salvar aqui mesmo assim"), 5)
        time.sleep(1.0)
        t = rr.textos()
        p = print_do_despejo(t)
        print(f"MEDIDA P11: antes {p_antes}, depois {p}", flush=True)
        if viu and not fechou:
            problemas.append("o Esc não fechou a pergunta")
        if p is None or p[1]:
            problemas.append(f"TESTE_PRINT {p} depois do Esc (esperado sem dados)")
        if os.listdir(nuvem):
            problemas.append("gravou na pasta da nuvem")
        if rc.NOME_DO_CODIGO not in u.geos(t):
            problemas.append("a janelinha do código fechou")
        conferir("P11", "o Esc na pergunta da nuvem limpa a imagem e não grava", REPROVA if problemas else OK,
                 "; ".join(problemas))
    finally:
        if rr is not None:
            rr.fechar()


def caso_disco_lento(fotos, tmp):
    """P12 e P13 (R2.8, achado 10 da revisão 32): cada gravação do cartão leva 5 s a mais, com o arquivo já aberto. No
    primeiro Print a janela responde e mostra a espera; no segundo, o Rustinho é fechado no meio e o PNG sai inteiro."""
    loja = os.path.join(tmp, "loja5")
    lento = os.path.join(tmp, "Lento")
    os.makedirs(loja)
    os.makedirs(lento)
    png, png2 = os.path.join(lento, "Rustinho-1.png"), os.path.join(lento, "Rustinho-2.png")
    rr = None
    try:
        rr = abrir_com_destinos(tmp, u.PROGRAMA, "|".join([endereco(png), endereco(png2)]), loja, fotos,
                                "t024_print_lento", {"RUSTINHO_TESTE_PRINT_LENTA": "5000"})
        if not criar_loja(rr):
            conferir("P12", "a janela responde durante a gravação", REPROVA, "a janelinha do código não apareceu")
            return
        rr.redimensionar(1920, 1080)
        time.sleep(1.0)
        problemas = []
        rr.clicar("Print")
        tocou = time.time()
        viu = esperar_texto(rr, FRASE_SALVANDO, 3)
        respondeu = time.time() - tocou
        if not viu:
            problemas.append("a janela não mostrou a espera durante a gravação (travou?)")
        elif os.path.exists(png):
            problemas.append("a gravação não foi lenta: o caso não prova nada")
        if not esperar_texto(rr, FRASE_SALVO, 15):
            problemas.append("sem a frase de salvo no fim")
        t = rr.textos()
        if d.tem_texto(t, FRASE_SALVANDO):
            problemas.append("a espera ficou na tela depois de salvar")
        tamanho = tamanho_do_png(png)
        if tamanho not in (None, (2400, 1500)) or os.listdir(lento) != ["Rustinho-1.png"]:
            problemas.append(f"a pasta não ficou só com o PNG inteiro ({len(os.listdir(lento))} arquivo(s))")
        print(f"MEDIDA P12: a espera apareceu {respondeu:.1f} s depois do Print", flush=True)
        conferir_disco("P12", "com o disco lento, a janela responde e mostra que está salvando", problemas, tamanho)

        problemas = []
        time.sleep(5)  # o aviso de salvo sai
        rr.clicar("Print")
        if not esperar_texto(rr, FRASE_SALVANDO, 3):
            problemas.append("o segundo Print não começou")
        d.base.xdo("key", "ctrl+shift+F11")
        if not esperar_texto(rr, "Fechar mesmo assim", 3):
            problemas.append("fechar não perguntou pelo código")
        if not rr.clicar("Fechar mesmo assim"):
            problemas.append("não foi possível confirmar a saída")
        # clicar procura o botão de novo. A gravação precisa continuar pendente até enviar o clique.
        if os.path.exists(png2):
            problemas.append("a segunda gravação já terminou ao enviar a confirmação de saída")
        try:
            rr.p.wait(20)
        except subprocess.TimeoutExpired:
            problemas.append("o programa não fechou")
        tamanho = tamanho_do_png(png2)
        if sorted(os.listdir(lento)) != ["Rustinho-1.png", "Rustinho-2.png"]:
            problemas.append(f"sobrou um pedaço ou faltou o cartão ({len(os.listdir(lento))} arquivo(s) na pasta)")
        elif tamanho not in (None, (2400, 1500)) or stat.S_IMODE(os.stat(png2).st_mode) != 0o600:
            problemas.append("o PNG não saiu inteiro e com 0600")
        conferir_disco("P13", "fechar no meio da gravação espera o cartão acabar", problemas, tamanho)
    finally:
        if rr is not None:
            rr.fechar()


def conferir_disco(codigo, nome, problemas, tamanho):
    if problemas:
        conferir(codigo, nome, REPROVA, "; ".join(problemas))
    elif tamanho is None:
        conferir(codigo, nome, INCONCLUSIVO, "sem o Pillow para verificar os pixels do PNG")
    else:
        conferir(codigo, nome, OK)


def caso_loja(fotos, tmp):
    """P7 (T-29): o programa da loja ignora o `--teste-destino-salvar`."""
    loja_prog = os.environ.get("RUSTINHO_PROGRAMA_LOJA", "")
    if not loja_prog or not os.access(loja_prog, os.X_OK):
        conferir("P7", "o programa da loja ignora o modo de teste", INCONCLUSIVO, "sem RUSTINHO_PROGRAMA_LOJA")
        return
    loja = os.path.join(tmp, "loja2")
    os.makedirs(loja)
    alvo = os.path.join(tmp, "alvo-da-loja.png")
    rr = None
    try:
        rr = abrir_com_destinos(tmp, loja_prog, endereco(alvo), loja, fotos, "t024_print_loja")
        if not criar_loja(rr):
            conferir("P7", "o programa da loja ignora o modo de teste", REPROVA, "a janelinha do código não apareceu")
            return
        rr.redimensionar(1920, 1080)
        time.sleep(1.0)
        rr.clicar("Print")
        # O diálogo aberto (revisão 36, R1): `TESTE_PRINT:-1|1|1` (-1 = o programa da loja não conta desenhos; os
        # dados guardados à espera da escolha; o diálogo de salvar visível) ou a janela "Salvar a imagem" na tela.
        aberto = esperar_condicao(rr, lambda x: dialogo_aberto(x) is True, 10)
        janela = aberto or janela_com_titulo(TITULO_DIALOGO, 3)
        t = rr.textos()
        p = print_do_despejo(t)
        print(f"MEDIDA P7: TESTE_PRINT {p}, diálogo no despejo {dialogo_aberto(t)}, janela do diálogo {janela}",
              flush=True)
        problemas = []
        if os.path.exists(alvo):
            problemas.append("gravou no destino da opção de teste")
        if p is None or p[0] != -1:
            problemas.append(f"TESTE_PRINT {p} (esperado -1 no programa da loja)")
        elif not p[1]:
            problemas.append("o Print não guardou os dados à espera da escolha")
        if not (aberto or janela):
            problemas.append("o diálogo de salvar não apareceu (nem no despejo nem como janela)")
        conferir("P7", "o programa da loja ignora o modo de teste e abre o diálogo", REPROVA if problemas else OK,
                 "; ".join(problemas))
    finally:
        if rr is not None:
            rr.fechar()


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            print(f"INCONCLUSIVO: falta o programa {p}")
            sys.exit(2)
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t024-")
    os.makedirs(fotos, exist_ok=True)
    d.base.exigir_isolamento(TELA)
    tmp = tempfile.mkdtemp(prefix="rustinho-t024-print-")
    xvfb_log = open(os.path.join(fotos, "xvfb.log"), "w")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1920x1080x24"), stdout=xvfb_log, stderr=xvfb_log)
    time.sleep(1)
    esperados = {"P1", "P2", "P3", "P4", "P5", "P6", "P7", "P8", "P8r", "P9", "P10", "P11", "P12", "P13"}
    conferir_detector_da_matriz()
    try:
        if xvfb.poll() is not None:
            print(f"INCONCLUSIVO: o Xvfb não abriu na tela {TELA}")
            sys.exit(2)
        for caso in (caso_teste, caso_erro, caso_esc_na_nuvem, caso_disco_lento, caso_loja):
            try:
                caso(fotos, tmp)
            except Exception as e:  # noqa: BLE001  (a falha conta e o roteiro segue)
                conferir("X-" + caso.__name__, "o caso chegou ao fim", REPROVA, f"{type(e).__name__}: {e}")
    finally:
        xvfb.terminate()
        xvfb.wait()
        xvfb_log.close()
        shutil.rmtree(tmp, ignore_errors=True)
        arqs, trechos = rc.limpar_pasta(fotos)
        print(f"MEDIDA limpador: {trechos} trecho(s) com a forma do código trocados em {arqs} arquivo(s)")
    for codigo in sorted(esperados - set(resultados)):
        conferir(codigo, "a conferência rodou", REPROVA, "não chegou a ser feita")
    marca = {OK: "✔", REPROVA: "✘", INCONCLUSIVO: "?"}
    for codigo in sorted(resultados):
        estado, nome, detalhe = resultados[codigo]
        print(f"  {marca[estado]} {codigo} [{estado}] {nome} — {detalhe}")
    estados = [e for e, _, _ in resultados.values()]
    print(f"\nRESULTADO: {estados.count(OK)} ok, {estados.count(REPROVA)} reprovadas, "
          f"{estados.count(INCONCLUSIVO)} inconclusivas; fotos em {fotos}")
    sys.exit(1 if REPROVA in estados else 2 if INCONCLUSIVO in estados else 0)


if __name__ == "__main__":
    main()
