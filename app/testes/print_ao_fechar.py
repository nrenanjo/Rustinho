#!/usr/bin/env python3
"""017 (T012): o programa fecha com o cartão do código ainda sendo gravado. Roda o programa de verdade, sem tela (offscreen),
no modo `rustinho --teste-fechar-gravando <entrada.json> <destino>` do build de teste: ele abre, fecha, e a gravação só anda
1,5 s depois de o laço da janela acabar. Quem segura a saída é o `main`.

- F1: o programa espera: sai com 0, e o cartão está inteiro na pasta, sem nenhum pedaço ao lado.
- F2: o disco que não responde (`RUSTINHO_TESTE_PRINT_PARADO=1`, com o limite encurtado por `RUSTINHO_TESTE_PRINT_ESPERA`):
  sai com 0 pouco depois do limite, sem cair, sem ficar preso, e deixa no registro o que houve.
- F3: o código não aparece no registro nem em arquivo nenhum da pasta pessoal: só no cartão, na pasta escolhida.
- F4 e F5: o disco volta depois do prazo, antes de autorizar a troca de nome. O antigo fica intacto.
- F6: depois de autorizada a troca, o aviso pede para conferir o resultado, sem garantir que a gravação falhou.
- F7: a falha no meio da escrita, depois de a janela fechar, avisa a pessoa mesmo antes do prazo.
- F8 e F9: se a pasta mudar de lugar ou o nome virar um atalho após o sinal, não trocar o destino.
- F10: o prazo do cartão não deixa o PDF que esperava a janela na pasta.
- F11 e F12: PDF em gravação ou com limpeza lenta também não deixa pedaços nem prende a janela.
- F13 a F15: a confirmação só permite substituir o arquivo que foi mostrado.
- F16 e F17: a janela continua desenhando durante a entrega, com sessão e trava reais.
- F18 a F20: a janela responde durante escrita, troca de nome e limpeza de PDF bloqueadas.
- F21: a confirmação de substituição não autoriza gravar no alvo novo de um atalho.
- F22 a F25: PDF em escrita ou na última troca quando a janela fecha ou o pai termina de repente.
- F26: falha persistente ao desfazer a troca exige aviso mesmo com a janela fechada.
- F27 a F32: fim da fila Qt antes e depois da troca do PDF, inclusive se surgir outro arquivo.
- F33 a F39: janela aberta ao trocar o destino ou perder o gravador antes da entrega, com leitor simulado.
- F40 a F42: o mesmo arquivo, regravado com tamanho e data originais, é recusado e preservado.

Uso:
    RUSTINHO_PROGRAMA=<rustinho do build de teste> python3 app/testes/print_ao_fechar.py
Sai com 0 (tudo certo), 1 (algo errado) ou 2 (inconclusivo: sem o programa).
"""
import json
import os
import subprocess
import sys
import tempfile
import time
from PIL import Image

CODIGO = "ABCD-EFGH-JKMN-PQRS-TVWX"
PNG = b"\x89PNG\r\n\x1a\n"
certos, errados = 0, 0


def conferir(nome, ok, detalhe=""):
    global certos, errados
    if ok:
        certos += 1
        print(f"✔ {nome}")
    else:
        errados += 1
        print(f"✘ {nome} ({detalhe})")


def png_inteiro(caminho):
    try:
        with Image.open(caminho) as imagem:
            imagem.verify()
        with Image.open(caminho) as imagem:
            imagem.load()
            return imagem.format == "PNG" and imagem.size == (2400, 1500)
    except (OSError, SyntaxError, ValueError):
        return False


def fechar_gravando(programa, raiz, extra, antes_de_liberar=None):
    """(saída, o que o programa escreveu, segundos, os arquivos da pasta escolhida, a pasta pessoal)"""
    casa, pasta = os.path.join(raiz, "casa"), os.path.join(raiz, "pen drive")
    os.makedirs(pasta)
    amb = {k: v for k, v in os.environ.items() if not k.startswith("RUSTINHO_")}
    amb.update(QT_QPA_PLATFORM="offscreen", HOME=casa, RUSTINHO_TESTE_AVISO_CARTAO="1", **extra)
    for nome, onde in (("XDG_DATA_HOME", ".local/share"), ("XDG_CONFIG_HOME", ".config"), ("XDG_CACHE_HOME", ".cache"),
                       ("XDG_STATE_HOME", ".local/state"), ("XDG_RUNTIME_DIR", "sessao"), ("TMPDIR", "tmp")):
        amb[nome] = os.path.join(casa, onde)
        os.makedirs(amb[nome], mode=0o700)
    entrada = os.path.join(raiz, "entrada.json")
    with open(entrada, "w", encoding="utf-8") as f:
        json.dump({"codigo": CODIGO, "matriz": ["10" * 14 + "1"] * 29, "loja": "Loja Exemplo", "computador": "Caixa 1",
                   "geradoEm": "2026-12-25 13:00"}, f)
    if extra.get("RUSTINHO_TESTE_PRINT_FALHA") in ("depois", "publicando"):
        with open(os.path.join(pasta, "Rustinho.png"), "wb") as f:
            f.write(b"anterior")
    comando = [programa, "--teste-fechar-gravando", entrada, os.path.join(pasta, "Rustinho.png")]
    antes = time.monotonic()
    if extra.get("RUSTINHO_TESTE_PRINT_PARADO"):
        import threading
        inicio = threading.Event()
        linhas = []
        with subprocess.Popen(comando, cwd=raiz, env=amb, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                              text=True, errors="replace") as p:
            def acompanhar_fim():
                for linha in p.stdout:
                    linhas.append(linha)
                    if "teste: início do encerramento" in linha:
                        inicio.set()

            leitor = threading.Thread(target=acompanhar_fim, daemon=True)
            leitor.start()
            comecou = inicio.wait(25)
            antes = time.monotonic()
            try:
                saida = p.wait(timeout=4) if comecou else "sem início"
            except subprocess.TimeoutExpired:
                saida = "preso"
            levou = time.monotonic() - antes
            leitor.join(12)
            if leitor.is_alive():
                p.kill()
                saida = "processo preso"
        return saida, "".join(linhas), levou, sorted(os.listdir(pasta)), casa
    if trava := extra.get("RUSTINHO_TESTE_PRINT_TRAVA"):
        import threading
        venceu = threading.Event()
        linhas = []
        # O gravador também tem o canal de diagnóstico. Esperar o fim do canal mediria os dois processos.
        with subprocess.Popen(comando, cwd=raiz, env=amb, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                              text=True, errors="replace") as p:
            def acompanhar():
                for linha in p.stdout:
                    linhas.append(linha)
                    if "o disco não respondeu" in linha:
                        venceu.set()

            leitor = threading.Thread(target=acompanhar, daemon=True)
            leitor.start()
            try:
                avisou = venceu.wait(12)
                saida = p.wait(timeout=1) if avisou else "sem aviso"
            except subprocess.TimeoutExpired:
                saida = "preso"
            finally:
                levou = time.monotonic() - antes
                if antes_de_liberar:
                    antes_de_liberar(pasta)
                with open(trava, "xb"):
                    pass
            leitor.join(15)
            if leitor.is_alive():
                p.kill()
                saida = "gravador preso"
        return saida, "".join(linhas), levou, sorted(os.listdir(pasta)), casa
    try:
        p = subprocess.run(comando, cwd=raiz,
                           env=amb, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", timeout=180)
        saida, texto = p.returncode, p.stdout
    except subprocess.TimeoutExpired as e:
        saida, texto = "preso", (e.stdout or b"").decode("utf-8", "replace")
    return saida, texto, time.monotonic() - antes, sorted(os.listdir(pasta)), casa


def onde_esta_o_codigo(texto, casa):
    achados = ["o registro"] if CODIGO in texto or CODIGO.replace("-", "") in texto else []
    for pasta, _, arquivos in os.walk(casa):
        for nome in arquivos:
            caminho = os.path.join(pasta, nome)
            with open(caminho, "rb") as f:
                dados = f.read()
            if any(c.encode(t) in dados for c in (CODIGO, CODIGO.replace("-", "")) for t in ("utf-8", "utf-16-le")):
                achados.append(caminho)
    return achados


def espera(programa, a):
    saida, texto, levou, na_pasta, casa = fechar_gravando(programa, a, {})
    detalhe = f"saiu com {saida} em {levou:.1f} s; na pasta: {na_pasta}; {texto.strip()[-300:]}"
    inteiro = png_inteiro(os.path.join(a, "pen drive", "Rustinho.png"))
    conferir("F1: o programa esperou o cartão, e ele está inteiro", saida == 0 and inteiro and na_pasta == ["Rustinho.png"],
             f"PNG inteiro={inteiro}, {detalhe}")
    conferir("F3: o código só está no cartão", onde_esta_o_codigo(texto, casa) == [], onde_esta_o_codigo(texto, casa))


def publicacao(programa, raiz):
    e = os.path.join(raiz, "e")
    saida, texto, levou, na_pasta, casa = fechar_gravando(
        programa, e, {"RUSTINHO_TESTE_PRINT_FALHA": "publicando", "RUSTINHO_TESTE_PRINT_ESPERA": "7000",
                      "RUSTINHO_TESTE_PRINT_TRAVA": os.path.join(e, "liberar")})
    etapas = [texto.find(m) for m in ("teste: publicando", "o disco não respondeu", "teste: publicou")]
    conferir("F6: com autorização definitiva, pede para conferir sem dizer que falhou",
             saida == 0 and 7 <= levou < 12 and 0 <= etapas[0] < etapas[1] < etapas[2]
             and "confira a imagem" in texto.lower() and "não foi salva" not in texto,
             f"saída {saida} em {levou:.1f} s, etapas {etapas}")
    conferir("F6: publicação autorizada terminou sem pedaços",
             na_pasta == ["Rustinho.png"] and png_inteiro(os.path.join(e, "pen drive", "Rustinho.png")), na_pasta)
    conferir("F6: a pessoa foi avisada para conferir", "teste: aviso visível: Confira a imagem" in texto)
    conferir("F6: o código não vazou", onde_esta_o_codigo(texto, casa) == [])


def destino_trocado(programa, raiz):
    if os.name != "posix":
        return

    def mudar_pasta(pasta):
        os.rename(pasta, pasta + "-movida")
        os.makedirs(pasta)

    def mudar_nome(pasta):
        os.rename(os.path.join(pasta, "Rustinho.png"), os.path.join(pasta, "anterior.png"))
        os.symlink("anterior.png", os.path.join(pasta, "Rustinho.png"))

    for caso, trocar in [("F8", mudar_pasta), ("F9", mudar_nome)]:
        base = os.path.join(raiz, caso)
        saida, texto, _, arquivos, _ = fechar_gravando(
            programa, base, {"RUSTINHO_TESTE_PRINT_FALHA": "publicando", "RUSTINHO_TESTE_PRINT_ESPERA": "7000",
                             "RUSTINHO_TESTE_PRINT_TRAVA": os.path.join(base, "liberar")}, trocar)
        pasta = os.path.join(base, "pen drive")
        if caso == "F8":
            pasta += "-movida"
            intacto = not arquivos and os.listdir(pasta) == ["Rustinho.png"]
        else:
            intacto = arquivos == ["Rustinho.png", "anterior.png"] and os.path.islink(os.path.join(pasta, "Rustinho.png"))
        with open(os.path.join(pasta, "Rustinho.png"), "rb") as f:
            intacto = intacto and f.read() == b"anterior"
        conferir(f"{caso}: mudança entre autorização e entrega preserva o destino",
                 saida == 0 and "teste: publicando" in texto and "teste: publicou" not in texto and intacto)


def janela(programa, raiz, fase, trocar_por_atalho=False, encerrar=None, trocar_pdf=None, sem_filho=False):
    import threading
    from pathlib import Path
    base = Path(raiz) / fase
    pasta, casa, trava = base / "pasta", base / "casa", base / "liberar"
    pasta.mkdir(parents=True)
    casa.mkdir()
    imagem = pasta / "Rustinho.png"
    if fase in ("confirmar", "trocado"):
        imagem.write_bytes(b"original")
    amb = {k: v for k, v in os.environ.items() if not k.startswith("RUSTINHO_")}
    amb.update(QT_QPA_PLATFORM="offscreen", HOME=str(casa), RUSTINHO_TESTE_AVISO_CARTAO="1",
               RUSTINHO_TESTE_JANELA_CARTAO=fase, RUSTINHO_TESTE_JANELA_ENDERECO=imagem.as_uri(),
               RUSTINHO_TESTE_PRINT_TRAVA=str(trava), RUSTINHO_TESTE_PRINT_PDF=str(pasta / "teste.pdf"))
    for nome in ("XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_STATE_HOME", "XDG_RUNTIME_DIR", "TMPDIR"):
        local = casa / nome
        local.mkdir(mode=0o700)
        amb[nome] = str(local)
    disputa = fase in ("chamar", "consultar")
    if disputa:
        amb["RUSTINHO_TESTE_PRINT_FALHA"] = "publicando"
    if encerrar in ("janela", "durante"):
        amb.update(RUSTINHO_TESTE_FECHAR_COM_PDF="1", RUSTINHO_TESTE_PRINT_ESPERA="900")
    if sem_filho:
        amb["RUSTINHO_TESTE_PDF_SEM_FILHO"] = "1"
    marca = "teste: publicando" if disputa else "teste: pausa " + fase
    parado, respondeu, acabou = threading.Event(), threading.Event(), threading.Event()
    fila_fechada = threading.Event()
    filho_saiu = threading.Event()
    linhas = []
    quadros = set()
    with subprocess.Popen([programa, "--teste-janela-cartao"], cwd=base, env=amb, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, text=True, errors="replace") as p:
        def acompanhar():
            for linha in p.stdout:
                if marca in linha:
                    parado.set()
                if "teste: encerrou a fila do Qt" in linha:
                    fila_fechada.set()
                if "teste: gravador saiu depois da troca" in linha:
                    filho_saiu.set()
                if "teste: quadro" in linha:
                    if parado.is_set() and not trava.exists():
                        quadros.add(linha.strip())
                        if len(quadros) >= 3:
                            respondeu.set()
                elif "teste:" in linha:
                    linhas.append(linha.strip())
            acabou.set()

        leitor = threading.Thread(target=acompanhar, daemon=True)
        leitor.start()
        if fase != "confirmar":
            limite = time.monotonic() + 25
            while not acabou.is_set() and time.monotonic() < limite and not parado.wait(0.05):
                pass
            if parado.is_set():
                if fase in ("aceite", "trocado"):
                    if imagem.exists():
                        imagem.rename(pasta / "original.png")
                    if trocar_por_atalho:
                        imagem.symlink_to("novo.png")
                    else:
                        imagem.write_bytes(b"outro")
                else:
                    respondeu.wait(2)
        pai_saiu = False
        qt_parou = False
        morte_simulada = sem_filho and filho_saiu.wait(4)
        preservado = None
        reescrever = trocar_pdf in ("reescrito", "mesma_data")
        outro = b"%PDF-trocado!" if reescrever else b"outro"
        mesma_data = False
        if trocar_pdf and parado.is_set():
            # O próprio ensaio ocupa o nome com outro arquivo e guarda a identidade.
            temporario = next(pasta.glob("*.part"), None)
            if trocar_pdf == "destino" and temporario:
                preservado = pasta / (temporario.stem[1:] + ".pdf")
            elif trocar_pdf == "temporario":
                preservado = temporario
            elif trocar_pdf == "entrega" or reescrever:
                preservado = next(pasta.glob("*.pdf"), None)
            if preservado:
                if reescrever:
                    antes = preservado.stat()
                    original = preservado.read_bytes()
                elif preservado.exists():
                    preservado.rename(base / "retirado")
                with preservado.open("wb" if reescrever else "xb") as f:
                    f.write(outro)
                    identidade = os.fstat(f.fileno()).st_ino
                if trocar_pdf == "mesma_data":
                    os.utime(preservado, ns=(antes.st_atime_ns, antes.st_mtime_ns))
                    depois = preservado.stat()
                    mesma_data = (antes.st_ino == depois.st_ino and antes.st_size == depois.st_size
                                  and antes.st_mtime_ns == depois.st_mtime_ns and original != outro
                                  and preservado.read_bytes() == outro)
        if encerrar == "durante" and parado.is_set():
            qt_parou = fila_fechada.wait(6) and p.poll() is None
        elif encerrar and parado.is_set():
            if encerrar == "abrupto":
                p.terminate()
            try:
                p.wait(timeout=6)
                pai_saiu = True
            except subprocess.TimeoutExpired:
                pass
        trava.touch()
        try:
            saida = p.wait(timeout=15)
        except subprocess.TimeoutExpired:
            p.kill()
            saida = "preso"
        leitor.join(5)
    texto = "\n".join(linhas)
    if fase in ("entrega_pdf", "fila_pdf") and not encerrar:
        rejeitar = bool(trocar_pdf or sem_filho)
        esperados = list(pasta.iterdir())
        if trocar_pdf:
            correto = (preservado and esperados == [preservado] and preservado.stat().st_ino == identidade
                       and preservado.read_bytes() == outro)
        elif sem_filho:
            correto = not esperados
        else:
            correto = (len(esperados) == 1 and esperados[0].suffix == ".pdf"
                       and esperados[0].read_bytes() == b"%PDF-ficticio")
        ok = (saida == 0 and acabou.is_set() and respondeu.is_set() and correto and morte_simulada == sem_filho
              and texto.count("teste: PDF terminou") == 1
              and texto.count("teste: PDF recusado") == int(rejeitar)
              and texto.count("teste: PDF entregue") == int(not rejeitar)
              and texto.count("teste: confirmou o PDF") == int(not rejeitar)
              and texto.count("teste: abriria PDF") == int(not rejeitar))
        if trocar_pdf == "mesma_data":
            ok = ok and mesma_data
            linhas.append(f"mesmo arquivo, tamanho e data, bytes diferentes={mesma_data}")
        return ok, f"saída={saida}, destino correto={bool(correto)}, etapas={linhas}"
    if trocar_pdf:
        intacto = (preservado and list(pasta.iterdir()) == [preservado] and preservado.stat().st_ino == identidade
                   and preservado.read_bytes() == b"outro")
        fim = (qt_parou and "teste: PDF terminou" not in texto if encerrar
               else "teste: PDF terminou" in texto)
        ok = saida == 0 and acabou.is_set() and respondeu.is_set() and intacto and fim
        return ok, f"saída={saida}, intacto={bool(intacto)}, disco={[a.suffix for a in pasta.iterdir()]}, etapas={linhas}"
    if encerrar:
        terminou = (saida == 0 if encerrar != "abrupto" else isinstance(saida, int) and saida != 0)
        precedeu = qt_parou if encerrar == "durante" else pai_saiu
        arquivos = [a.suffix for a in pasta.iterdir()]
        ok = (terminou and precedeu and acabou.is_set() and parado.is_set() and respondeu.is_set()
              and "teste: sessão ativa" in texto and "teste: PDF terminou" not in texto and not arquivos)
        return ok, f"saída={saida}, encerrou antes de liberar={precedeu}, disco={arquivos}, etapas={linhas}"
    ok = saida == 0 and acabou.is_set() and "teste: sessão ativa" in texto
    if fase != "confirmar":
        ok = ok and parado.is_set()
    if fase in ("aceite", "confirmar", "trocado"):
        ok = ok and "teste: cartão substituir" in texto
        if fase == "confirmar":
            ok = ok and "teste: cartão salvo" in texto and png_inteiro(imagem)
        elif trocar_por_atalho:
            ok = (ok and "teste: cartão salvo" not in texto and imagem.is_symlink()
                  and not (pasta / "novo.png").exists() and (pasta / "original.png").read_bytes() == b"original")
        else:
            ok = ok and "teste: cartão salvo" not in texto and imagem.read_bytes() == b"outro"
    elif disputa:
        resposta = "saída recusada" if fase == "chamar" else "consulta recusada"
        ok = (ok and respondeu.is_set() and resposta in texto and "teste: consultou ocupado antes da entrega" in texto
              and "teste: cartão salvo" in texto and png_inteiro(imagem))
    else:
        arquivos = list(pasta.iterdir())
        correto = not arquivos if fase == "limpeza" else (len(arquivos) == 1 and arquivos[0].suffix == ".pdf"
                   and arquivos[0].read_bytes() == b"%PDF-ficticio")
        ok = ok and respondeu.is_set() and "teste: PDF terminou" in texto and correto
    return ok, f"saída={saida}, quadros={len(quadros)}, etapas={linhas}"


def casos_da_janela(programa, raiz):
    fases = ("aceite", "confirmar", "trocado", "chamar", "consultar", "escrita", "troca", "limpeza")
    for numero, fase in enumerate(fases, 13):
        ok, detalhe = janela(programa, raiz, fase)
        print(f"MEDIDA F{numero}: {detalhe}")
        conferir(f"F{numero}: janela real, {fase}", ok)
    if os.name == "posix":
        ok, detalhe = janela(programa, os.path.join(raiz, "atalho"), "trocado", trocar_por_atalho=True)
        print(f"MEDIDA F21: {detalhe}")
        conferir("F21: trocar por atalho não autoriza outro destino", ok)
    casos_pdf_ao_fechar(programa, raiz)


def casos_pdf_ao_fechar(programa, raiz, tipos=("janela", "abrupto")):
    for numero, tipo in [(22, "janela"), (24, "abrupto")]:
        if tipo not in tipos:
            continue
        for i, fase in enumerate(("escrita", "troca"), numero):
            ok, detalhe = janela(programa, os.path.join(raiz, tipo), fase, encerrar=tipo)
            print(f"MEDIDA F{i}: {detalhe}")
            conferir(f"F{i}: fim {tipo} durante {fase} deixa a pasta intacta", ok)


def aviso_reversao(programa, raiz):
    if not sys.platform.startswith("linux"):
        return
    import threading
    from pathlib import Path
    base = Path(raiz) / "reversao"
    sinais = base / "sinais"
    sinais.mkdir(parents=True)
    pasta = base / "pen drive"
    def mover():
        limite = time.monotonic() + 20
        while not (sinais / "conferido").exists():
            if time.monotonic() >= limite:
                return
            time.sleep(0.02)
        pasta.rename(base / "movida")
        pasta.mkdir()
        (sinais / "siga").touch()

    mover_pasta = threading.Thread(target=mover, daemon=True)
    mover_pasta.start()
    saida, texto, _, arquivos, _ = fechar_gravando(programa, str(base), {
        "RUSTINHO_TESTE_PRINT_REVERSAO": str(sinais), "RUSTINHO_TESTE_REVERSAO_PERSISTENTE": "1"})
    mover_pasta.join(1)
    conferir("F26: pede conferência quando o disco recusa a reversão",
             saida == 0 and "teste: reversão interrompida" in texto and "gravou: 6" in texto
             and "teste: aviso visível: Confira a pasta" in texto and "não foi salva" not in texto
             and not arquivos and png_inteiro(base / "movida" / "Rustinho.png"), texto[-280:])


def casos_entrega_pdf(programa, raiz):
    casos = [("ultima_leitura", "durante", None), ("entrega_pdf", "durante", None),
             ("entrega_pdf", "abrupto", None), ("entrega_pdf", "durante", "entrega"),
             ("ultima_leitura", None, "destino"), ("ultima_leitura", None, "temporario")]
    for numero, (fase, encerrar, trocar) in enumerate(casos, 27):
        ok, detalhe = janela(programa, os.path.join(raiz, f"F{numero}"), fase, encerrar=encerrar, trocar_pdf=trocar)
        print(f"MEDIDA F{numero}: {detalhe}")
        conferir(f"F{numero}: preserva a pasta durante {fase}, fim={encerrar}, outro arquivo={trocar}", ok)


def casos_finais_pdf(programa, raiz):
    casos = [("entrega", False), (None, True), (None, False), ("entrega", True), ("reescrito", False),
             ("entrega", False), ("reescrito", False)]
    for i, (trocar, sem_filho) in enumerate(casos, 33):
        fase = "fila_pdf" if i >= 38 else "entrega_pdf"
        ok, detalhe = janela(programa, os.path.join(raiz, f"F{i}"), fase,
                             trocar_pdf=trocar, sem_filho=sem_filho)
        print(f"MEDIDA F{i}: {detalhe}")
        conferir(f"F{i}: {fase}, janela aberta, troca={trocar}, gravador encerrado={sem_filho}", ok)


def casos_mesma_data(programa, raiz):
    for i, (fase, sem_filho) in enumerate([("entrega_pdf", False), ("fila_pdf", False), ("entrega_pdf", True)], 40):
        ok, detalhe = janela(programa, os.path.join(raiz, f"F{i}"), fase,
                             trocar_pdf="mesma_data", sem_filho=sem_filho)
        print(f"MEDIDA F{i}: {detalhe}")
        conferir(f"F{i}: {fase}, recusa e preserva conteúdo diferente com mesma data, gravador encerrado={sem_filho}", ok)


def main():
    programa = os.environ.get("RUSTINHO_PROGRAMA", "")
    if not os.path.isfile(programa):
        print(f"? INCONCLUSIVO: sem o programa ({programa!r})")
        return 2
    programa = os.path.abspath(programa)
    with tempfile.TemporaryDirectory(prefix="rustinho-fechar-") as raiz:
        a, b = os.path.join(raiz, "a"), os.path.join(raiz, "b")
        espera(programa, a)

        saida, texto, levou, na_pasta, casa = fechar_gravando(
            programa, b, {"RUSTINHO_TESTE_PRINT_PARADO": "1", "RUSTINHO_TESTE_PRINT_ESPERA": "1500",
                          "RUSTINHO_TESTE_PRINT_PDF": os.path.join(b, "pdf", "teste.pdf")})
        print(f"MEDIDA F2: prazo de 1,5 s, saída em {levou:.3f} s desde o encerramento")
        conferir("F2: com o disco parado, saiu sem cair e sem ficar preso", saida == 0 and 1.5 <= levou < 3 and na_pasta == [],
                 f"saiu com {saida} em {levou:.1f} s; na pasta: {na_pasta}; {texto.strip()[-300:]}")
        conferir("F2: o registro diz que a imagem não foi salva", "o disco não respondeu" in texto, texto.strip()[-300:])
        conferir("F2: a pessoa viu que a imagem não foi salva", "teste: aviso visível: A imagem do código não foi salva" in texto)
        conferir("F10: no prazo do cartão, o PDF pendente também sai", os.path.isdir(os.path.join(b, "pdf"))
                 and not os.listdir(os.path.join(b, "pdf")))
        conferir("F3: nem com o disco parado", onde_esta_o_codigo(texto, casa) == [], onde_esta_o_codigo(texto, casa))

        for caso, teste, marca in [("F11", "RUSTINHO_TESTE_PDF_EM_ANDAMENTO", "teste: PDF gravado antes da fila"),
                                   ("F12", "RUSTINHO_TESTE_PDF_LIMPEZA_LENTA", "teste: limpeza lenta do PDF")]:
            base = os.path.join(raiz, caso)
            pasta = os.path.join(base, "pdf")
            saida, texto, levou, arquivos, _ = fechar_gravando(programa, base, {
                "RUSTINHO_TESTE_PRINT_PARADO": "1", "RUSTINHO_TESTE_PRINT_ESPERA": "1500",
                "RUSTINHO_TESTE_PRINT_PDF": os.path.join(pasta, "teste.pdf"), teste: os.path.join(base, "sinal")})
            restos = os.listdir(pasta) if os.path.isdir(pasta) else ["sem pasta"]
            print(f"MEDIDA {caso}: prazo de 1,5 s, saída em {levou:.3f} s desde o encerramento")
            conferir(f"{caso}: saída no prazo sem deixar pedaços do PDF",
                     saida == 0 and 1.5 <= levou < 3 and not arquivos and marca in texto and not restos,
                     f"saída={saida}, tempo={levou:.3f}, PDF={restos}, marca={marca in texto}")

        c = os.path.join(raiz, "c")
        saida, texto, levou, na_pasta, casa = fechar_gravando(
            programa, c, {"RUSTINHO_TESTE_PRINT_FALHA": "depois", "RUSTINHO_TESTE_PRINT_ESPERA": "7000"})
        with open(os.path.join(c, "pen drive", "Rustinho.png"), "rb") as f:
            intacto = f.read() == b"anterior"
        etapas = [texto.find(m) for m in ("teste: depois da escrita", "o disco não respondeu", "teste: arquivo destruido")]
        conferir("F4: ao vencer o prazo depois da escrita, limpa o temporário e preserva o destino",
                 saida == 0 and levou < 90 and 0 <= etapas[0] < etapas[1] < etapas[2]
                 and intacto and na_pasta == ["Rustinho.png"], f"saída {saida}, etapas {etapas}, pasta {na_pasta}")
        conferir("F4: o código não vazou", onde_esta_o_codigo(texto, casa) == [])

        d = os.path.join(raiz, "d")
        saida, texto, levou, na_pasta, casa = fechar_gravando(
            programa, d, {"RUSTINHO_TESTE_PRINT_FALHA": "depois", "RUSTINHO_TESTE_PRINT_ESPERA": "7000",
                          "RUSTINHO_TESTE_PRINT_TRAVA": os.path.join(d, "liberar")})
        etapas = [texto.find(m) for m in ("teste: depois da escrita", "teste: gravador bloqueado",
                                         "o disco não respondeu", "teste: arquivo destruido")]
        conferir("F5: saiu sem esperar a liberação do gravador", saida == 0 and 7 <= levou < 12
                 and 0 <= etapas[0] < etapas[1] < etapas[2] < etapas[3], f"saída {saida} em {levou:.1f} s, etapas {etapas}")
        with open(os.path.join(d, "pen drive", "Rustinho.png"), "rb") as f:
            intacto = f.read() == b"anterior"
        conferir("F5: ao destravar, limpou sem publicar", intacto and na_pasta == ["Rustinho.png"], na_pasta)
        conferir("F5: o código não vazou", onde_esta_o_codigo(texto, casa) == [])
        publicacao(programa, raiz)
        saida, texto, _, arquivos, _ = fechar_gravando(
            programa, os.path.join(raiz, "falha"), {"RUSTINHO_TESTE_PRINT_FALHA": "meio"})
        conferir("F7: falha antes do prazo e depois da janela fechada tem aviso visível",
                 saida == 0 and "gravou: 4" in texto and "teste: aviso visível: A imagem do código não foi salva" in texto
                 and not arquivos, texto[-240:])
        destino_trocado(programa, raiz)
        casos_da_janela(programa, raiz)
        aviso_reversao(programa, raiz)
        casos_entrega_pdf(programa, raiz)
        casos_finais_pdf(programa, raiz)
        casos_mesma_data(programa, raiz)
    print(f"\n{certos} certos, {errados} errados")
    return 1 if errados else 0


if __name__ == "__main__":
    sys.exit(main())
