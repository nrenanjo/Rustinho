#!/usr/bin/env python3
"""Teste das telas da navegação guiada (piloto 0.9.16).

Peças › Importar XML sem o CNPJ da loja › campo no vão › Abrir a tela Configurações › Loja › volta a Peças.
Abre o Rustinho de verdade numa tela virtual (Xvfb), escolhe os arquivos na
janela de arquivos de verdade (a pasta pessoal do teste é temporária, com os
XMLs em Downloads) e confere, pelos textos da tela, pelo banco e pela cor dos
pixels (o escurecimento):

A janela de arquivos do Qt 6.4 usada aqui (sem o seletor do sistema) marca
um arquivo por vez; o caso "um dos arquivos some e os outros ficam" é
conferido no núcleo (testes_nav::nav01_arquivos_conferir_separa_os_que_faltam).

  A. gerente: leva a Configurações › Loja (a orientação diz "volta para
     Peças"; a seta é só o desenho) e destaca o campo; CNPJ inválido não volta e mantém o que foi digitado; CNPJ
     válido volta a Peças, reabre a importação com os arquivos, lê de novo e
     avisa "Configurações salvas."; nada é cadastrado
     sozinho; só uma tela de Configurações na pilha.
  B. desistir (Esc e, na segunda vez, seta do vão): volta a Peças com os arquivos escolhidos,
     sem marcar o requisito; "Tentar de novo" leva outra vez (uma só).
  C. a pasta escolhida some enquanto a pessoa está nas Configurações: avisa,
     sem ler nem cadastrar nada sozinho.
  D. Configurações aberta à mão: sem orientação nem escurecimento.
  E. caixa, janela pequena: digita a senha do gerente ao abrir a importação
     (lote 2, PEND-38/H02); nas Configurações, pede a senha do gerente antes;
     com ela, o campo fica à vista (rolagem) e o fluxo termina igual.

    python3 app/testes/telas_navegacao_guiada.py [pasta para as fotos]
    RUSTINHO_TELA=:92 python3 app/testes/telas_navegacao_guiada.py   (outra tela virtual)
    RUSTINHO_TEMA=roxo python3 app/testes/telas_navegacao_guiada.py  (no Planeta Roxo; 0.9.18)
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
from telas_d09 import PROGRAMA, RAIZ, conferir, simples  # noqa: E402
import tela_virtual  # noqa: E402

# A tela virtual pode ser trocada (RUSTINHO_TELA=:88) quando a :83 estiver
# ocupada (por exemplo, por outro teste rodando ao mesmo tempo).
base.TELA = os.environ.get("RUSTINHO_TELA", ":83")
TELA = base.TELA
# Tema da loja de teste (0.9.18): vazio = o de sempre (cinza); "dely_noite" ou "cerejeira".
TEMA = os.environ.get("RUSTINHO_TEMA", "")
CNPJ_BOM = "11.444.777/0001-61"
CNPJ_RUIM = "11.444.777/0001-00"
EXEMPLO = os.path.join(RAIZ, "nucleo", "tests", "pki", "xml", "r13_venda.xml")


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), check=True)


def tema_por_fora(pasta):
    """Grava o tema pedido (RUSTINHO_TEMA) na loja de teste, pelo núcleo (os
    gatilhos da troca de dados precisam das funções do Rustinho)."""
    if not TEMA:
        return
    base._aux_nucleo.executar(
        "estavel", "executar_por_fora",
        {
            "RUSTINHO_LOJA_TESTE": pasta,
            "RUSTINHO_SQL": f"INSERT INTO config (chave, valor) VALUES ('tela_tema', '{TEMA}') "
                            "ON CONFLICT (chave) DO UPDATE SET valor = excluded.valor;",
        },
        raiz=RAIZ,
    )


def banco(pasta, sql, *p):
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    try:
        r = c.execute(sql, p).fetchall()
        c.commit()
        return r
    finally:
        c.close()


def cnpj_gravado(pasta):
    r = banco(pasta, "SELECT valor FROM config WHERE chave = 'loja_cnpj'")
    return r[0][0] if r else ""


def pixel(foto, x, y):
    """(r, g, b) de um ponto da foto."""
    s = subprocess.run(["convert", foto, "-crop", f"1x1+{x}+{y}", "-depth", "8", "txt:-"],
                       capture_output=True, text=True, check=True).stdout
    cor = s.splitlines()[-1].split("#")[1][:6]
    return tuple(int(cor[i:i + 2], 16) for i in (0, 2, 4))


def brilho(c):
    return sum(c) / 3


# Mesma altura nas duas caixas, longe do texto, dos ícones e da borda do vão.
CAMPO_NO_DESTAQUE = (312, 420)
CAMPO_FORA = (640, 420)
FUNDO = (1200, 740)


def escurecimento(com_guia, sem_guia):
    """(passou, detalhe). Mede o campo no destaque contra o campo fora, na
    mesma foto. Onde o fundo não é preto, confere também o mesmo ponto do
    fundo com e sem a guia (no AMOLED o fundo é #000000 e não tem como
    escurecer)."""
    dentro = brilho(pixel(com_guia, *CAMPO_NO_DESTAQUE))
    fora = brilho(pixel(com_guia, *CAMPO_FORA))
    antes = brilho(pixel(sem_guia, *FUNDO))
    depois = brilho(pixel(com_guia, *FUNDO))
    fundo_conta = antes > 15
    passou = dentro - fora > 15 and (not fundo_conta or antes - depois > 15)
    detalhe = (f"campo {dentro:.0f} no destaque, {fora:.0f} fora; fundo {antes:.0f} → {depois:.0f}"
               + ("" if fundo_conta else " (preto, não conta)"))
    return passou, detalhe


def janela_de_arquivos(titulo, segundos=10):
    """(x, y, largura, altura, id) da janela de arquivos ou de pasta do Qt com esse
    título, ou None. Desde o Qt 6.8, no X11, ela abre numa janela à parte
    (QQuickFileDialogImpl e QQuickFolderDialogImpl usam Popup.Window), fora
    da lista de textos da tela do Rustinho."""
    fim = time.time() + segundos
    while True:
        s = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", titulo],
                           env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
        for janela in s.stdout.split():
            g = subprocess.run(["xdotool", "getwindowgeometry", "--shell", janela],
                               env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
            d = dict(x.split("=", 1) for x in g.stdout.split() if "=" in x)
            if all(k in d for k in ("X", "Y", "WIDTH", "HEIGHT")):
                return int(d["X"]), int(d["Y"]), int(d["WIDTH"]), int(d["HEIGHT"]), janela
        if time.time() >= fim:
            return None
        time.sleep(0.5)


def primeiro_arquivo(casa):
    """O primeiro arquivo que a janela de arquivos lista em Downloads (pelo
    filtro: XML, ZIP ou RAR, em ordem alfabética)."""
    pasta = os.path.join(casa, "Downloads")
    nomes = sorted((n for n in os.listdir(pasta) if n.lower().endswith((".xml", ".zip", ".rar"))), key=str.lower)
    if not nomes:
        raise RuntimeError(f"nenhum XML em {pasta}")
    return os.path.join(pasta, nomes[0])


def devolver_teclado():
    """Sem gerenciador de janelas (tela virtual), o teclado não volta sozinho
    para a janela do Rustinho quando a de arquivos fecha: as teclas (CNPJ,
    Esc, F2) se perderiam. Na área de trabalho, quem devolve é o gerenciador."""
    for busca in (["--class", "rustinho"], ["--name", "Rustinho"]):
        s = subprocess.run(["xdotool", "search", "--onlyvisible", *busca],
                           env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
        if s.stdout.split():
            xdo("windowfocus", "--sync", s.stdout.split()[0])
            time.sleep(0.3)
            return


class Rustinho(base.Rustinho):
    def __init__(self, pasta, tela, props, fotos, nome, casa):
        # A pasta pessoal do teste: a janela de arquivos abre em Downloads.
        self.casa = casa
        antes = os.environ.get("HOME")
        os.environ["HOME"] = casa
        try:
            super().__init__(pasta, tela, props, fotos, nome)
        finally:
            os.environ["HOME"] = antes

    def tem(self, texto):
        return any(simples(texto) in simples(t) for _, _, t in self.textos())

    def esperar(self, texto, segundos=15):
        for _ in range(int(segundos / 0.5)):
            try:
                if self.tem(texto):
                    return True
            except RuntimeError:
                pass
            time.sleep(0.5)
        return False

    def posicao(self, texto):
        for x, y, t in self.textos():
            if simples(t) == simples(texto):
                return x, y
        return None

    def abrir_janela(self, botao, titulo):
        """Importar XML › botão. Devolve ("dentro", posição do Open) quando a
        janela de arquivos fica dentro da tela (Qt anterior ao 6.8) ou
        ("aparte", (x, y, largura, altura)) quando ela abre numa janela à
        parte (Qt 6.8 ou mais novo no X11)."""
        if not self.clicar("Importar XML"):
            raise RuntimeError(f"não achei Importar XML (veja {self.saida})")
        time.sleep(1.2)
        # Lote 2 (PEND-38/H02, DP-52 (b)): quem não é gerente digita a senha do
        # gerente ao abrir a importação, antes de escolher os arquivos.
        senha = getattr(self, "senha_da_tela", None)
        if senha:
            self.pediu_senha_da_tela = self.esperar("Importar cadastros: autorize o acesso")
            self.autorizar("Importar cadastros: autorize o acesso", senha)
            time.sleep(1.5)
        if not self.clicar(botao):
            raise RuntimeError(f"não achei {botao} (veja {self.saida})")
        time.sleep(2)
        aberto = self.posicao("Open")
        if aberto:
            return "dentro", aberto
        janela = janela_de_arquivos(titulo)
        if not janela:
            raise RuntimeError(f"a janela de arquivos não abriu (veja {self.saida})")
        return "aparte", janela

    def fechou(self, titulo):
        if janela_de_arquivos(titulo, segundos=0):
            raise RuntimeError(f"a janela de arquivos não fechou (veja {self.saida})")
        devolver_teclado()

    def escolher_arquivo(self):
        """Importar XML › Escolher arquivos › o primeiro da lista › Open."""
        titulo = "Escolha os XMLs das notas"
        modo, p = self.abrir_janela("Escolher arquivos", titulo)
        if modo == "dentro":
            # A lista começa 235 px acima do botão Open.
            xdo("mousemove", str(p[0] - 257), str(p[1] - 235), "click", "1")
            time.sleep(0.5)
            xdo("mousemove", str(p[0]), str(p[1]), "click", "1")
            time.sleep(3)
            return
        # Ctrl+L abre o campo do caminho; com o caminho de um arquivo, Enter
        # escolhe e fecha, como o Abrir (igual no Qt 6.8 e no 6.12; a posição
        # dos arquivos na lista muda entre eles).
        xdo("windowfocus", "--sync", p[4])
        time.sleep(0.5)
        xdo("key", "ctrl+l")
        time.sleep(0.5)
        xdo("type", "--delay", "20", primeiro_arquivo(self.casa))
        time.sleep(0.3)
        xdo("key", "Return")
        time.sleep(3)
        self.fechou(titulo)

    def escolher_pasta(self):
        """Importar XML › Escolher uma pasta › sobe uma pasta › Downloads › Open."""
        titulo = "Escolha a pasta com os XMLs"
        modo, p = self.abrir_janela("Escolher uma pasta", titulo)
        if modo == "dentro":
            # A seta de subir fica 384 px à esquerda e 292 px acima do Open; a
            # primeira linha da lista, 265 px à esquerda e 230 px acima.
            subir, primeira, abrir = (p[0] - 384, p[1] - 292), (p[0] - 265, p[1] - 230), p
            xdo("mousemove", str(subir[0]), str(subir[1]), "click", "1")
            time.sleep(1)
            xdo("mousemove", str(primeira[0]), str(primeira[1]), "click", "1")
            time.sleep(0.5)
            xdo("mousemove", str(abrir[0]), str(abrir[1]), "click", "1")
            time.sleep(3)
            return
        # Na janela à parte (Qt 6.8 e 6.12): a seta de subir fica a 41 px do
        # canto, e subir já marca a pasta de onde se veio (Downloads:
        # QQuickFolderDialogImpl::updateSelectedFolder). Abrir fica 180 px
        # antes da borda direita e 30 px acima da de baixo.
        x, y, largura, altura, _ = p
        xdo("mousemove", str(x + 41), str(y + 41), "click", "1")
        time.sleep(1.5)
        xdo("mousemove", str(x + largura - 180), str(y + altura - 30), "click", "1")
        time.sleep(3)
        self.fechou(titulo)

    def encolher(self, largura, altura):
        ids = subprocess.run(["xdotool", "search", "--onlyvisible", "--class", "rustinho"],
                             env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True).stdout.split()
        for i in ids:
            xdo("windowsize", i, str(largura), str(altura))
        time.sleep(1.5)

    def autorizar(self, motivo, senha):
        """A senha só pode ir para o pedido do gerente que corresponde a este passo."""
        def pediu(t):
            if not base.no_cartao_do_vao(t, motivo):
                return False
            cx, cy, w, h = base.geos_de(t, "fundoDaJanelinha")[0]
            return any(s == "Senha do gerente" and (x, y, "TESTE_ROTULO_COM_FOCO") in t
                       and cx < x < cx + w and cy < y < cy + h
                       and (0, 0, f"RECORTE:{x},{y}") not in t for x, y, s in t)
        if not pediu(self.esperar_vao(pediu, 15)):
            raise RuntimeError(f"faltou o pedido do gerente no vão para {motivo}")
        xdo("type", "--delay", "80", senha)
        xdo("key", "Return")

    def campo_do_cnpj(self):
        """Uma falta só: o campo e a opção de abrir a tela ficam no vão, ainda na origem."""
        def botao(t):
            vao = base.vao_da_tela(t)
            if not vao or not vao["parado"] or base.erro_da_seta_do_vao(t) or (0, 0, "TESTE_PILHA:2") not in t:
                return None
            no_vao = [s for x, y, s in t if vao["corte"] < y < vao["corte"] + vao["altura"]
                      and (0, 0, f"RECORTE:{x},{y}") not in t]
            if not any(simples(s) in ("cnpj", "cnpj da loja") for s in no_vao):
                return None
            return next((s for s in no_vao if simples(s).startswith("abrir a tela") and "configuracoes" in simples(s)), None)
        return botao(self.esperar_vao(botao, 15))

    def abrir_loja_pela_guia(self, origem=""):
        """O atalho para a tela completa deve manter a orientação e a seta até resolver ou desistir."""
        botao = self.campo_do_cnpj()
        self.foto("-campo-no-vao")
        return bool(botao and self.clicar(botao) and self.guia_na_loja(origem))

    def guia_na_loja(self, origem=""):
        # A orientação diz a origem na ida. Assim que acende o campo, dá o passo de preenchimento.
        viu_origem = not origem
        fim = time.monotonic() + 15
        while time.monotonic() < fim:
            t = self.textos()
            if any(s.startswith("Falta o CNPJ da loja.") and "volta para " + origem in s for _, _, s in t):
                viu_origem = True
            if ((0, 0, "TESTE_PILHA:3") in t and (0, 0, "TESTE_DESTAQUE_ATIVO:1") in t
                    and base.pilula_no_vao(t, "Falta o CNPJ da loja. Digite o CNPJ e toque em Salvar (F2).", fixo=True) == ""):
                return viu_origem
            time.sleep(0.1)
        return False

    def pedir_consulta(self):
        """A senha junto do CNPJ serve para salvar ali. Abrir a tela pede autorização para consultar."""
        botao = self.campo_do_cnpj()
        return bool(botao and base.no_cartao_do_vao(self.textos(), "Senha do gerente") and self.clicar(botao))

    def uma_orientacao_cnpj(self):
        t = self.esperar_vao()
        return (sum("falta o cnpj da loja" in simples(s) for _, _, s in t if not s.startswith("TESTE_")) == 1
                and not base.geos_de(t, "cartaoNotificacao"))

    def voltar_pela_guia(self):
        t = self.textos_para_clicar()
        if base.erro_da_seta_do_vao(t):
            return False
        x, y, w, h = base.setas_da_tela(t)[1]
        xdo("mousemove", str(x + w // 2), str(y + h // 2), "click", "1")
        return True

    def digitar_cnpj(self, cnpj):
        xdo("key", "ctrl+a")
        xdo("type", "--delay", "40", cnpj)
        time.sleep(0.3)
        xdo("key", "F2")
        time.sleep(3)


def nota_em_espera(pasta, nome, destinatario_longo=False):
    """Prepara a fila local de Ana com o XML fictício já usado na navegação."""
    import hashlib
    import json
    from xml.etree import ElementTree

    caminho = os.path.join(pasta, nome)
    # A loja modelo já lançou a nota de exemplo. Um segundo arquivo da mesma chave
    # é ignorado pela fila, portanto simular uma outra nota, só para conferência.
    from pathlib import Path
    xml = Path(EXEMPLO).read_text(encoding="utf-8")
    anterior = ElementTree.fromstring(xml).find(".//{*}infNFe").attrib["Id"][3:]
    nova = anterior[:-2] + "95"
    assert nova != anterior
    Path(caminho).write_text(xml.replace(anterior, nova), encoding="utf-8")
    n = ElementTree.parse(caminho).find(".//{*}infNFe")
    destinatario = n.findtext("{*}dest/{*}xNome")
    if destinatario_longo:
        destinatario = "EMPRESA COM NOME MUITO LONGO QUE OCUPA DUAS LINHAS NO CARTAO DO XML LTDA"
    def documento(grupo):
        d = n.findtext("{*}" + grupo + "/{*}CNPJ")
        return f"{d[:2]}.{d[2:5]}.{d[5:8]}/{d[8:12]}-{d[12:]}"

    nota = dict(chave=n.attrib["Id"].removeprefix("NFe"), numero=n.findtext("{*}ide/{*}nNF"),
                serie=n.findtext("{*}ide/{*}serie"), emitenteNome=n.findtext("{*}emit/{*}xNome"),
                emitenteDocumento=documento("emit"), destinatarioNome=destinatario,
                destinatarioDocumento=documento("dest"), emissao="08/10/2026", total="1.100,50",
                arquivos=[dict(nome=nome, caminho=caminho)])
    estado = json.dumps({"notas": [nota]})
    soma = hashlib.sha256(estado.encode()).hexdigest()
    # Os gatilhos de trabalho usam as funções da conexão do Rustinho.
    literal = banco(pasta, "SELECT quote(?)", estado)[0][0]
    sql = f"""INSERT INTO trabalho
        (id,usuario_id,dispositivo_origem,tipo,alvo_id,titulo,estado_json,resumo_sha256,
         criado_em,atualizado_em,atualizado_ms,guardado_aqui_ms,anotado)
        VALUES ('fila-exemplo',(SELECT id FROM usuario WHERE nome='Ana'),
        (SELECT valor FROM config WHERE chave='dispositivo_id'),'importacao','compras','Fila fictícia',{literal},'{soma}',
        datetime('now'),datetime('now'),unixepoch()*1000,unixepoch()*1000,1)"""
    base._aux_nucleo.executar("estavel", "executar_por_fora",
                              {"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_SQL": sql}, raiz=RAIZ)


def casa_com_xmls(raiz, nomes):
    casa = tempfile.mkdtemp(prefix="casa-", dir=raiz)
    os.makedirs(os.path.join(casa, "Downloads"))
    for n in nomes:
        shutil.copy(EXEMPLO, os.path.join(casa, "Downloads", n))
    return casa


def main():
    for p in ("Xvfb", "xdotool", "import", "convert"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-nav-")
    os.makedirs(fotos, exist_ok=True)
    raiz = tempfile.mkdtemp(prefix="rustinho-nav-")
    pasta = os.path.join(raiz, "loja")
    modelo = os.path.join(raiz, "loja-modelo")
    os.makedirs(modelo)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    certo = True

    def ok(nome, condicao, foto=""):
        nonlocal certo
        print(("✔ " if condicao else "✘ ") + nome + ("" if condicao else f" (foto: {foto})"))
        certo &= bool(condicao)

    try:
        # A loja de teste vem sem o CNPJ. Cada cenário começa de uma cópia dela.
        base.montar_loja(modelo)
        tema_por_fora(modelo)

        def loja_nova():
            shutil.rmtree(pasta, ignore_errors=True)
            shutil.copytree(modelo, pasta)

        loja_nova()
        ok("loja de teste sem CNPJ", cnpj_gravado(pasta) == "")
        pessoas_antes = banco(pasta, "SELECT COUNT(*) FROM pessoa")[0][0]

        # ---------------- A. gerente: o fluxo completo ----------------
        casa = casa_com_xmls(raiz, ["a-nota.xml", "b-nota.xml"])
        r = Rustinho(pasta, "TelaPecas", {}, fotos, "A-gerente", casa)
        try:
            r.entrar("Ana")
            sem_guia = r.foto("-0-pecas")
            r.escolher_arquivo()
            ok("A: do campo no vão, abriu Configurações › Loja", r.abrir_loja_pela_guia("Peças"), r.foto("-1"))
            f = r.foto("-1-guia")
            t = r.textos()
            # D-V1 (dono, 07/11/2026): a seta é só o desenho; o destino aparece na orientação.
            certo &= conferir("A: orientação e origem no voltar", f, t,
                              tem=["Falta o CNPJ da loja", "Digite o CNPJ e toque em Salvar (F2)."],
                              igual=["Configurações"], sem_igual=["Início"])
            ok("A: uma orientação só, no vão", r.uma_orientacao_cnpj(), f)
            # Escurecimento: fora do destaque fica mais escuro (ver escurecimento()).
            passou, detalhe = escurecimento(f, sem_guia)
            ok(f"A: o resto da tela escurece ({detalhe})", passou, f)
            ok("A: nada gravado ainda", cnpj_gravado(pasta) == "")
            # CNPJ inválido: fica, mostra o erro, mantém o digitado.
            r.digitar_cnpj(CNPJ_RUIM)
            f = r.foto("-2-invalido")
            certo &= conferir("A: CNPJ inválido não volta", f, r.textos(),
                              tem=["CNPJ inválido", "Não foi salvo", CNPJ_RUIM], igual=["Configurações"])
            ok("A: inválido não foi gravado", cnpj_gravado(pasta) == "")
            # CNPJ válido: volta a Peças, reabre a importação, lê de novo.
            r.digitar_cnpj(CNPJ_BOM)
            ok("A: voltou a Peças", r.esperar("Importar cadastros por XML"), r.foto("-3"))
            time.sleep(2)
            f = r.foto("-3-voltou")
            t = r.textos()
            certo &= conferir("A: requisito satisfeito e importação restaurada", f, t,
                              tem=["Configurações salvas.", "Importar cadastros por XML",
                                   "Não encontrei nenhuma nota nestes arquivos.", "1 arquivo ignorado"],
                              igual=["Peças"], nao_tem=["Falta o CNPJ da loja", "Cadastrados:", "Aguarde"])
            ok("A: o CNPJ válido foi gravado", cnpj_gravado(pasta) == "11444777000161")
            ok("A: nada cadastrado sozinho", banco(pasta, "SELECT COUNT(*) FROM pessoa")[0][0] == pessoas_antes)
            # Sem telas a mais na pilha: o Esc volta um passo, depois pergunta
            # o que fazer com os arquivos escolhidos (024 T118: nada se perde
            # sem perguntar) e o próximo volta ao Início (não a outra
            # Configurações).
            xdo("key", "Escape")
            time.sleep(1)
            ok("A: o Esc volta à escolha, com o arquivo ainda lá", r.tem("1 arquivo escolhido: a-nota.xml"), r.foto("-3b"))
            xdo("key", "Escape")
            ok("A: sair pergunta pelos arquivos escolhidos", r.esperar("Sair da importação?"), r.foto("-3c"))
            r.clicar("Descartar")
            time.sleep(1)
            xdo("key", "Escape")
            time.sleep(1.5)
            ok("A: pilha sem telas repetidas (Esc vai ao Início)", r.tem("Buscar peça:") and not r.tem("CNPJ da loja"),
               r.foto("-4-inicio"))
        finally:
            r.fechar()

        # ---------------- B. desistir ----------------
        loja_nova()
        casa = casa_com_xmls(raiz, ["a-nota.xml", "b-nota.xml"])
        r = Rustinho(pasta, "TelaPecas", {}, fotos, "B-desistir", casa)
        try:
            r.entrar("Ana")
            r.escolher_arquivo()
            ok("B: pediu só o campo no vão, sem sair de Peças", r.campo_do_cnpj(), r.foto("-1"))
            xdo("key", "Escape")
            ok("B: voltou a Peças", r.esperar("Importar cadastros por XML"), r.foto("-2"))
            time.sleep(1)
            f = r.foto("-2-voltou")
            certo &= conferir("B: arquivos mantidos, requisito não marcado", f, r.textos(),
                              tem=["1 arquivo escolhido: a-nota.xml", "Tentar de novo"],
                              igual=["TESTE_GUIA:", "TESTE_DESTAQUE_ATIVO:0"],
                              nao_tem=["Requisito satisfeito", "Configurações salvas.", "Falta o CNPJ da loja"])
            ok("B: nada gravado", cnpj_gravado(pasta) == "")
            r.clicar("Tentar de novo")
            ok("B: tentar de novo permite abrir a tela completa", r.abrir_loja_pela_guia(), r.foto("-3"))
            ok("B: uma orientação só, no vão", r.uma_orientacao_cnpj(), r.foto("-3b"))
            ok("B: a seta do vão volta a Peças com o arquivo", r.voltar_pela_guia() and r.esperar("Tentar de novo")
               and r.tem("1 arquivo escolhido: a-nota.xml") and not r.tem("Falta o CNPJ da loja")
               and cnpj_gravado(pasta) == "", r.foto("-4"))
        finally:
            r.fechar()

        # ---------------- C. um arquivo some no meio ----------------
        loja_nova()
        casa = casa_com_xmls(raiz, ["a-nota.xml", "b-nota.xml"])
        r = Rustinho(pasta, "TelaPecas", {}, fotos, "C-pasta-sumiu", casa)
        try:
            r.entrar("Ana")
            r.escolher_pasta()
            ok("C: do campo no vão, abriu Configurações", r.abrir_loja_pela_guia(), r.foto("-1"))
            os.rename(os.path.join(casa, "Downloads"), os.path.join(casa, "Downloads-movida"))
            r.digitar_cnpj(CNPJ_BOM)
            ok("C: voltou a Peças", r.esperar("Importar cadastros por XML"), r.foto("-2"))
            time.sleep(2)
            certo &= conferir("C: avisa que a pasta sumiu, sem ler nada sozinho", r.foto("-2-voltou"), r.textos(),
                              tem=["não estão mais no lugar (Downloads)", "Escolha de novo", "Configurações salvas."],
                              nao_tem=["notas lidas", "nota lida", "Cadastrados:", "Aguarde"])
        finally:
            r.fechar()

        # ---------------- D. Configurações aberta à mão ----------------
        r = Rustinho(pasta, "TelaConfiguracoes", {}, fotos, "D-manual", casa)
        try:
            r.entrar("Ana")
            time.sleep(1)
            f = r.foto("-1")
            certo &= conferir("D: à mão, como sempre", f, r.textos(), igual=["Configurações"],
                              nao_tem=["Falta o CNPJ", "Requisito"], sem_igual=["Peças"])
        finally:
            r.fechar()

        # ---------------- E. caixa e janela pequena ----------------
        loja_nova()
        casa = casa_com_xmls(raiz, ["a-nota.xml"])
        r = Rustinho(pasta, "TelaPecas", {}, fotos, "E-caixa-pequena", casa)
        try:
            r.entrar("Bia")
            r.senha_da_tela = base.SENHA["Ana"]
            r.escolher_arquivo()
            ok("E: pediu a senha ao abrir a importação (lote 2)", getattr(r, "pediu_senha_da_tela", False), r.foto("-0"))
            clicou = r.pedir_consulta()
            ok("E: pede a senha do gerente", r.esperar("Configurações da loja: autorize a consulta"), r.foto("-1"))
            # A consulta geral é autorizada ainda em Peças, antes de abrir Configurações.
            certo &= conferir("E: orientação da senha", r.foto("-1b"), r.textos(),
                              tem=["Configurações da loja: autorize a consulta"],
                              igual=["Senha do gerente", "TESTE_PILHA:2"], sem_igual=["CNPJ da loja"])
            # Janela pequena antes de liberar: o campo tem de ficar à vista.
            r.encolher(760, 480)
            r.autorizar("Configurações da loja: autorize a consulta", base.SENHA["Ana"])
            ok("E: do campo no vão à tela autorizada", clicou and r.guia_na_loja(), r.foto("-2"))
            p = r.posicao("CNPJ da loja")
            f = r.foto("-2-pequena")
            ok("E: com a senha, o campo do CNPJ fica à vista", p is not None and 0 < p[1] < 480, f)
            certo &= conferir("E: orientação do CNPJ", f, r.textos(), tem=["Falta o CNPJ da loja"],
                              igual=["TESTE_PILHA:3", "CNPJ da loja"])
            r.digitar_cnpj(CNPJ_BOM)
            # D-09: cada gravação do caixa pede a senha do gerente (a guia não
            # pula isso).
            ok("E: salvar pede a senha do gerente de novo", r.esperar("Autorize: configurações da loja"),
               r.foto("-3a"))
            ok("E: sem a senha, nada gravado", cnpj_gravado(pasta) == "")
            r.autorizar("Autorize: configurações da loja", base.SENHA["Ana"])
            ok("E: voltou a Peças", r.esperar("Configurações salvas.") and r.esperar("Importar cadastros por XML"), r.foto("-3"))
            ok("E: CNPJ gravado", cnpj_gravado(pasta) == "11444777000161")
        finally:
            r.fechar()
    finally:
        xvfb.terminate()
        shutil.rmtree(raiz, ignore_errors=True)
    print("fotos em", fotos)
    sys.exit(0 if certo else 1)


if __name__ == "__main__":
    main()
