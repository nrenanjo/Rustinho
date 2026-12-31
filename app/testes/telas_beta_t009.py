#!/usr/bin/env python3
"""0.9.19 Beta, fase B (010, T009): as telas novas da seção "Caixas da loja".

- T1 (P2): "Aprovar este mesmo computador" não aparece num computador já aprovado na loja.
- T2 (P3): a lista "Computadores aprovados por gerente" mostra a Ana com o computador que ela aprovou (este).
- T3 (P1 e P3): "Retirar todos" pede o motivo e a senha do gerente; a senha errada mostra "A senha não confere." e deixa
  tentar de novo; com a certa, o núcleo responde. Como o único computador aprovado pela Ana é este (que fica de fora),
  nada é retirado, e a tela mostra o texto do núcleo.
- T5 (P0): "Tornar gerente" na ficha de Usuários: sem a senha do gerente, o texto no campo; com a errada, "A senha
  não confere."; com a certa, a Bia vira gerente e ganha a conta dela.
- T4: zero TypeError/ReferenceError nos registros.
- T8a (T022): a janelinha do código abre no vão, e a foto dela sai com o código e o QR cobertos de preto.
- T8b (T022, revisão 30, achado 1; vão da 0.9.20): a pergunta "Você anotou…?" ocupa o vão no lugar do código. O código e o
  QR somem da tela enquanto ela está aberta, e o zbarimg não lê nada nela. Sem o zbarimg, inconclusivo.

Uso: python3 telas_beta_t009.py [pasta das fotos]. Precisa de Xvfb, xdotool e ImageMagick; o programa vem de
RUSTINHO_PROGRAMA (o T8b usa também o zbarimg). Rodar sempre isolado da rede (o executor confinado, ou o
rodar_isolado.sh). Sai com 0 se aprovado, 1 se reprovado e 2 se inconclusivo.
"""

import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

os.environ.setdefault("RUSTINHO_TELA", ":69")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import telas_dev2_protocolo4 as d  # noqa: E402  (os auxiliares do roteiro da Beta e a loja criada pela tela)
import tela_virtual  # noqa: E402

u, base, tema = d.u, d.base, d.tema
TELA = u.TELA
NADA_DA_CONTA = "Nenhum computador aprovado por este gerente pode ser retirado daqui"


def esperar_raiz(loja, fotos, logs):
    """O motor do Rustinho torna a loja a raiz ao começar."""
    rr = u.Rustinho(loja, "TelaInicio", {}, fotos, "t009_raiz")
    logs.append(rr.saida)
    try:
        fim = time.time() + 90
        while time.time() < fim:
            try:
                if d.banco(loja, "SELECT COUNT(*) FROM loja_raiz WHERE id = 1") > 0:
                    return True
            except sqlite3.OperationalError as erro:
                if "schema has changed" not in str(erro).lower():
                    raise
            time.sleep(0.5)
        return False
    finally:
        rr.fechar()


def caixas_da_loja(fotos, logs, conferir):
    loja = tempfile.mkdtemp(prefix="rustinho-t009-loja-")
    rr = None
    try:
        d.preparar_loja_pela_tela(loja, fotos, logs)
        if not esperar_raiz(loja, fotos, logs):
            conferir("T1", "a loja virou a raiz", False, "a linha-raiz não apareceu em 90 s")
            return
        rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "caixas"}, fotos, "t009_caixas")
        logs.append(rr.saida)
        rr.entrar("Ana")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Este caixa é aprovado na loja"), 30)
        rr.foto("-1-caixas")
        aprovado = d.tem_texto(t, "Este caixa é aprovado na loja")
        sem_botao = not d.tem_texto(t, "Aprovar este mesmo computador")
        # Revisão 31, M1: numa loja de um computador só, a faixa não aparece (este computador não sai por aqui).
        sem_faixa = not d.tem_texto(t, "Computadores aprovados")
        conferir("T1", "num computador aprovado, nem \"Aprovar este mesmo\" nem a faixa de retirar",
                 aprovado and sem_botao and sem_faixa,
                 f"aprovado {aprovado}; botão ausente {sem_botao}; faixa ausente {sem_faixa}")
        rr.fechar()
        rr = None

        # Revisão 31, M2: a chave anotada deste computador trocada por uma que a loja não conhece (com o programa
        # fechado): a tela o vê como não aprovado. "Aprovar este mesmo" aparece, pede a senha (a errada deixa tentar
        # de novo) e chega ao núcleo, que confere a identidade de verdade e responde que ele já está aprovado.
        c = sqlite3.connect(os.path.join(loja, "rustinho.db"))
        try:
            # Os gatilhos do banco usam funções que o programa registra ao abrir; aqui, equivalentes simples.
            import uuid
            from datetime import datetime, timezone
            c.create_function("rustinho_id", 0, lambda: str(uuid.uuid4()))
            c.create_function("rustinho_agora", 0, lambda: datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%fZ"))
            c.create_function("rustinho_conexao", 0, lambda: 999999)
            c.create_function("rustinho_excecao_do_registro", 0, lambda: 0)
            c.create_function("rustinho_operacao", 0, lambda: None)
            c.create_function("normalizar", 1, lambda x: x)
            c.create_function("rustinho_historia", 3, lambda base, historia, base_da_base: None)
            c.execute("UPDATE config SET valor = ? WHERE chave = 'p4_chave_publica'", ("ab" * 32,))
            c.commit()
        finally:
            c.close()
        aprovacoes_antes = d.banco(loja, "SELECT COUNT(*) FROM caixa_aprovacao")
        rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "caixas"}, fotos, "t009_caixas_2")
        logs.append(rr.saida)
        rr.entrar("Ana")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Aprovar este mesmo computador"), 30)
        botao = d.tem_texto(t, "Aprovar este mesmo computador")
        d.trazer_a_vista(rr, "Aprovar este mesmo computador")
        rr.foto("-5-aprovar-este")
        errada = certa = False
        if botao and rr.clicar("Aprovar este mesmo computador"):
            t = d.esperar(rr, lambda x: d.tem_texto(x, "Senha do gerente"), 15)
            if d.tem_texto(t, "Senha do gerente") and d.clicar_abaixo(rr, "Senha do gerente"):
                d.digitar("senha-errada-2")
                rr.clicar("Confirmar")
                t = d.esperar(rr, lambda x: d.tem_texto(x, "A senha não confere"), 15)
                errada = d.tem_texto(t, "A senha não confere")
                if errada and d.clicar_abaixo(rr, "Senha do gerente"):
                    d.digitar("12345678")
                    rr.clicar("Confirmar")
                    t = d.esperar(rr, lambda x: d.tem_texto(x, "Este computador já está aprovado na loja"), 20)
                    certa = d.tem_texto(t, "Este computador já está aprovado na loja")
        rr.foto("-6-aprovar-este-resposta")
        # Revisão 34, B-34: a resposta fica numa janelinha até a pessoa ler.
        janelinha = d.tem_texto(rr.textos(), "Este computador não foi aprovado")
        d.clicar_ultimo(rr, "Entendi")
        time.sleep(0.6)
        certa = certa and janelinha
        aprovacoes = d.banco(loja, "SELECT COUNT(*) FROM caixa_aprovacao")
        conferir("T2", "\"Aprovar este mesmo\" aparece, pede a senha e chega ao núcleo",
                 botao and errada and certa and aprovacoes == aprovacoes_antes,
                 f"botão {botao}; a errada mostrada {errada}; a resposta do núcleo {certa}; "
                 f"aprovações {aprovacoes_antes} → {aprovacoes}")

        # Revisão 31, M1: agora o computador de verdade conta como "fora este" (a anotada é outra): a faixa aparece.
        abriu = d.abrir_assunto_caixas(rr, "Computadores aprovados")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Computadores aprovados por gerente"))
        rr.foto("-2-gerentes")
        lista = abriu and d.tem_texto(t, "Computadores aprovados por gerente") and d.tem_texto(t, "Ana: 1 computador aprovado (fora este)")
        conferir("T6", "a faixa mostra quantos dá para retirar, fora este", lista,
                 f"textos: {[x for x in d.textos_limpos(t) if 'aprovad' in base.simples(x)][:6]}")

        d.trazer_a_vista(rr, "Retirar todos")
        if not rr.clicar("Retirar todos"):
            conferir("T3", "\"Retirar todos\" pede o motivo e a senha", False, "o botão não foi achado")
            return
        t = d.esperar(rr, lambda x: d.tem_texto(x, "por que saem da loja"), 10)
        motivo = d.tem_texto(t, "por que saem da loja")
        if motivo:
            d.digitar("a senha vazou (teste da T009)")
            d.clicar_ultimo(rr, "Retirar todos")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Senha do gerente"), 15)
        pediu = motivo and d.tem_texto(t, "Senha do gerente")
        errada_mostrada = False
        if pediu and d.clicar_abaixo(rr, "Senha do gerente"):
            d.digitar("senha-errada-1")
            rr.clicar("Confirmar")
            t = d.esperar(rr, lambda x: d.tem_texto(x, "A senha não confere"), 15)
            errada_mostrada = d.tem_texto(t, "A senha não confere") and d.tem_texto(t, "Senha do gerente")
            rr.foto("-3-senha-errada")
        enviada = False
        if errada_mostrada and d.clicar_abaixo(rr, "Senha do gerente"):
            d.digitar("12345678")
            enviada = rr.clicar("Confirmar")
        t = d.esperar(rr, lambda x: d.tem_texto(x, NADA_DA_CONTA), 30)
        rr.foto("-4-resposta")
        resposta = d.tem_texto(t, NADA_DA_CONTA)
        retiradas = d.banco(loja, "SELECT COUNT(*) FROM caixa_retirada")
        conferir("T3", "\"Retirar todos\" pede o motivo e a senha; a errada deixa tentar de novo",
                 motivo and pediu and errada_mostrada and enviada and resposta and retiradas == 0,
                 f"motivo {motivo}; pediu a senha {pediu}; a errada mostrada {errada_mostrada}; enviada {enviada}; "
                 f"texto do núcleo {resposta}; retiradas gravadas {retiradas}")
        rr.fechar()
        rr = None
        tornar_gerente(loja, fotos, logs, conferir)
    finally:
        if rr is not None:
            rr.fechar()
        shutil.rmtree(loja, ignore_errors=True)


def foto_coberta(rr, sufixo, retangulo):
    """T024c (AL-4): a foto da tela com o retângulo do código (pixels lógicos da janela) coberto de preto. A foto crua
    fica numa pasta temporária fora das fotos e é apagada. Sem o retângulo ou sem o Pillow, nenhuma foto."""
    if retangulo is None:
        return None
    try:
        from PIL import Image, ImageDraw
    except ImportError:
        return None
    tmp = tempfile.mkdtemp(prefix="rustinho-t009-foto-")
    try:
        crua = os.path.join(tmp, "crua.png")
        subprocess.run(["import", "-window", "root", crua], env=dict(os.environ, DISPLAY=TELA), check=True)
        img = Image.open(crua).convert("RGB")
        x, y, w, h = retangulo
        ax, ay = rr.ponto(x, y)
        bx, by = rr.ponto(x + w, y + h)
        ImageDraw.Draw(img).rectangle([ax - 8, ay - 8, bx + 8, by + 8], fill=(0, 0, 0))
        caminho = os.path.join(rr.fotos, rr.nome + sufixo + ".png")
        img.save(caminho)
        return caminho
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


# As duas regiões que saem cobertas de toda foto da janelinha do código (AL-4, T022): o código e o QR dele.
REGIOES_DO_CODIGO = (("do código", "codigoDeRecuperacaoMostrado"), ("do QR", "qrDoCodigoDeRecuperacao"))


def regioes_ausentes(t):
    """R2.8 (R5): as regiões do código que o despejo não traz, ou traz sem tamanho."""
    geos = u.geos(t)
    return [nome for nome, chave in REGIOES_DO_CODIGO if chave not in geos or min(geos[chave][2:4]) <= 0]


def foto_do_codigo(rr, sufixo, t):
    """R2.8 (R5): (foto, regiões à mostra). A foto da janelinha do código só fica na pasta das fotos com as duas regiões
    no despejo e pretas na foto: faltando uma, nada é fotografado; aparecendo uma, a foto é apagada."""
    faltam = regioes_ausentes(t)
    if faltam:
        return None, [f"{nome} (ausente do despejo)" for nome in faltam]
    foto = foto_coberta(rr, sufixo, area_do_codigo(t))
    a_mostra = regioes_nao_pretas(rr, foto, t) if foto else []
    if a_mostra:
        os.remove(foto)
        return None, a_mostra
    return foto, []


def area_do_codigo(t):
    """AN-6 (parecer 104): o retângulo do código mais a área do texto dele (o `RET:` da máscara), para o bloco preto
    cobrir também o texto que passar do item. T022: o retângulo cobre também o QR do mesmo código
    (`qrDoCodigoDeRecuperacao`). R2.8 (R5): sem uma das duas regiões, nada (antes, sem o QR no despejo, a foto saía
    cobrindo só o texto)."""
    if regioes_ausentes(t):
        return None
    geos = u.geos(t)
    geo = geos["codigoDeRecuperacaoMostrado"]
    x, y, w, h = geo
    area = geo
    for rx, ry, rw, rh, cw, ch, texto in u.rets(t):
        if re.fullmatch(r"•{4}(-•{4}){4}", texto):
            ax, ay = min(x, rx), min(y, ry)
            bx, by = max(x + w, rx + max(rw, cw)), max(y + h, ry + max(rh, ch))
            area = ax, ay, bx - ax, by - ay
            break
    qr = geos["qrDoCodigoDeRecuperacao"]
    ax, ay = min(area[0], qr[0]), min(area[1], qr[1])
    bx, by = max(area[0] + area[2], qr[0] + qr[2]), max(area[1] + area[3], qr[1] + qr[3])
    return ax, ay, bx - ax, by - ay


def regioes_nao_pretas(rr, caminho, t):
    """Revisão 34, R3 (controle positivo do T8b): o zbarimg não lê QR pela metade, então "não leu nada" não prova a
    cobertura. Cada região que tem de sair coberta, tirada do despejo por conta própria (o item do código e o QR, sem
    passar pela `area_do_codigo`), precisa estar toda preta na foto. Devolve os nomes das que não estão.
    Análise 37, achado 11: as duas regiões são obrigatórias (a janelinha tem o QR desde a T022); a que faltar no
    despejo também volta como falha, para o T8b nunca dizer "o código e o QR" tendo conferido só um."""
    from PIL import Image
    geos = u.geos(t)
    regioes, falhas = [], []
    for nome, chave in REGIOES_DO_CODIGO:
        if chave in geos:
            regioes.append((nome, geos[chave]))
        else:
            falhas.append(f"{nome} (ausente do despejo)")
    with Image.open(caminho) as img:
        rgb = img.convert("RGB")
        for nome, (x, y, w, h) in regioes:
            ax, ay = rr.ponto(x, y)
            bx, by = rr.ponto(x + w, y + h)
            if any(maior > 0 for _, maior in rgb.crop((round(ax), round(ay), round(bx), round(by))).getextrema()):
                falhas.append(nome)
    return falhas


def qr_legivel_na_foto(caminho):
    """T022 (revisão 30, achado 1): o zbarimg lê algum código na foto já coberta? True, False ou None (sem o zbarimg).
    O que ele lê nunca é impresso nem gravado."""
    if not shutil.which("zbarimg"):
        return None
    r = subprocess.run(["zbarimg", "--raw", "-q", caminho], capture_output=True, text=True, timeout=30)
    lido = any(linha.strip() for linha in r.stdout.splitlines())
    # Revisão 31, N1: só a saída 4 ("nada lido") ou 0 conta; 1 a 3 são erros do zbarimg (a foto não abriu) e não podem
    # virar "não leu nada": viram inconclusivo.
    if r.returncode == 4 or (r.returncode == 0 and not lido):
        return False
    if r.returncode == 0:
        return True
    return None


def qr_legivel_na_tela():
    """O zbarimg lê algum código na tela de agora? A foto crua fica numa pasta temporária, fora das fotos, e é apagada."""
    tmp = tempfile.mkdtemp(prefix="rustinho-t009-foto-")
    try:
        crua = os.path.join(tmp, "crua.png")
        subprocess.run(["import", "-window", "root", crua], env=dict(os.environ, DISPLAY=TELA), check=True)
        return qr_legivel_na_foto(crua)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def codigo_de_recuperacao(fotos, logs, conferir):
    """T8 (revisão 31, A1): ao criar a loja, a janelinha "Código de recuperação" aparece com o código, não fecha pelo
    Esc, fecha pelo "Anotei" e não aparece de novo ao reabrir."""
    loja = tempfile.mkdtemp(prefix="rustinho-t009-codigo-")
    rr = None
    try:
        rr = u.Rustinho(loja, "TelaInicio", {}, fotos, "t009_codigo")
        logs.append(rr.saida)
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Nome da loja"), 30)
        for rotulo, valor in (("Nome da loja", "Loja do Código"), ("Seu nome", "Ana"), ("Senha", "12345678"),
                              ("Repita a senha", "12345678")):
            d.clicar_abaixo(rr, rotulo)
            d.digitar(valor)
        d.trazer_a_vista(rr, "Começar")
        rr.clicar("Começar")
        # 0.9.20: ela abre no vão. Antes de ele parar, o código anda na tela, e a cobertura ficaria fora do lugar.
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Código de recuperação") and base.janelinha_no_vao(x) == "", 30)
        no_vao = base.janelinha_no_vao(t)
        # T024c (AL-4): a foto sai com o retângulo do código coberto de preto; sem o retângulo, nenhuma foto.
        foto, descobertas = foto_do_codigo(rr, "-1-codigo", t) if no_vao == "" else (None, [])
        conferir("T8a", "a janelinha do código abre no vão, e a foto dela sai com o código e o QR cobertos",
                 no_vao == "" and not descobertas and (None if foto is None else True),
                 f"no vão: {no_vao or 'certa'}; regiões à mostra: {descobertas}; foto {foto}")
        apareceu = base.no_cartao_do_vao(t, "Código de recuperação") and base.no_cartao_do_vao(t, "Não aparece outra vez")
        # T024c (RCOP): o despejo mascara o código; confere a máscara em 5 grupos de 4, nunca o valor.
        codigo = [x for x in d.textos_limpos(t) if re.fullmatch(r"•{4}(-•{4}){4}", x)]
        base.xdo("key", "Escape")
        time.sleep(0.8)
        ficou = d.tem_texto(rr.textos(), "Código de recuperação")
        # T023 (parecer 116, B-5): fechar o Rustinho com o código ainda na tela pergunta antes ("Você anotou…?"); o
        # programa continua aberto e, desistindo da pergunta (Esc), o código continua na tela.
        base.xdo("key", "ctrl+shift+F11")
        pergunta = "Você anotou o código de recuperação?"
        t = d.esperar(rr, lambda x: base.no_cartao_do_vao(x, pergunta), 10)
        perguntou = base.no_cartao_do_vao(t, pergunta) and rr.p.poll() is None
        # T022 (revisão 30, achado 1): antes, a pergunta ficava por cima de uma janelinha mais larga, com o QR e o fim do código
        # à mostra. No vão da 0.9.20 só há lugar para uma: com a pergunta, nada do código está na tela, nem escrito nem no QR.
        escritos = [x for x in d.textos_limpos(t) if re.fullmatch(r"•{4}(-•{4}){4}", x)]
        sumiram = regioes_ausentes(t) == [nome for nome, _ in REGIOES_DO_CODIGO] and not escritos
        legivel = qr_legivel_na_tela() if perguntou and sumiram else None
        conferir("T8b", "com a pergunta no vão, o código e o QR não aparecem",
                 False if not perguntou or not sumiram else None if legivel is None else not legivel,
                 f"no vão: {base.janelinha_no_vao(t) or 'certa'}; fora da tela: {regioes_ausentes(t)}; escritos: {len(escritos)}; "
                 f"o zbarimg leu um código: {legivel}")
        base.xdo("key", "Escape")
        t = d.esperar(rr, lambda x: base.no_cartao_do_vao(x, "Não aparece outra vez"), 6)
        continua = rr.p.poll() is None and base.no_cartao_do_vao(t, "Não aparece outra vez") and not d.tem_texto(t, pergunta)
        rr.clicar("Anotei")
        time.sleep(0.8)
        fechou = not d.tem_texto(rr.textos(), "Código de recuperação")
        rr.fechar()
        rr = u.Rustinho(loja, "TelaInicio", {}, fotos, "t009_codigo_2")
        logs.append(rr.saida)
        rr.entrar("Ana")
        time.sleep(2)
        nao_voltou = not d.tem_texto(rr.textos(), "Código de recuperação")
        conferir("T8", "o código de recuperação aparece uma vez, e só o \"Anotei\" o fecha",
                 apareceu and bool(codigo) and ficou and perguntou and continua and fechou and nao_voltou,
                 f"apareceu {apareceu}; código {codigo}; ficou com o Esc {ficou}; fechar sem anotar pergunta "
                 f"{perguntou}; desistindo da pergunta o código continua {continua}; fechou com o Anotei {fechou}; "
                 f"não voltou ao reabrir {nao_voltou}")
    finally:
        if rr is not None:
            rr.fechar()
        shutil.rmtree(loja, ignore_errors=True)


def tornar_gerente(loja, fotos, logs, conferir):
    """T5 (P0): na ficha de Usuários, "Tornar gerente" cria a Bia gerente; sem a senha do gerente, o texto aparece no
    campo; com a errada, "A senha não confere."; com a certa, a Bia vira gerente e ganha a conta dela."""
    contas_antes = d.banco(loja, "SELECT COUNT(*) FROM conta_evento WHERE tipo = 'criacao'")
    rr = u.Rustinho(loja, "TelaUsuarios", {"comecarNovo": True}, fotos, "t009_usuarios")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Tornar gerente"), 20)
        if not d.tem_texto(t, "Tornar gerente"):
            conferir("T5", "\"Tornar gerente\" na ficha de Usuários", False, "a opção não apareceu")
            return
        rr.clicar("Como aparece na tela de entrada")
        d.digitar("Bia")
        rr.clicar("Tornar gerente")
        # Revisão 31, B-17: com "Tornar gerente", a dica é a da senha de gerente.
        rr.clicar("Senha de gerente (pelo menos 4 caracteres)")  # M-28 (T013)
        d.digitar("bia-gerente-26")
        rr.clicar("Repita a senha")
        d.digitar("bia-gerente-26")
        # Revisão 31, M5: o "Salvar" fica à vista rolando a própria ficha (antes, passava da borda e a ficha não rolava).
        salvar_a_vista = False
        for _ in range(12):
            _, _, largura, altura = tema.janela_do_rustinho()
            ys = [y for _, y, tx in rr.textos() if base.simples(tx) == "salvar"]
            if ys and 60 < ys[-1] < altura - 30:
                salvar_a_vista = True
                break
            px, py = rr.ponto(largura - 230, altura // 2)
            base.xdo("mousemove", str(px), str(py), "click", "--repeat", "3", "5")
            time.sleep(0.4)
        rr.foto("-0-salvar-a-vista")
        conferir("T7", "o \"Salvar\" da ficha fica à vista (a ficha rola)", salvar_a_vista,
                 f"à vista {salvar_a_vista}")
        rr.clicar("Salvar")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Digite também a sua senha de gerente"), 15)
        pediu = d.tem_texto(t, "Digite também a sua senha de gerente")
        rr.foto("-1-sem-senha")
        d.clicar_abaixo(rr, "Senha de um gerente (para confirmar)")
        d.digitar("senha-errada-1")
        rr.clicar("Salvar")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "A senha não confere"), 15)
        errada = d.tem_texto(t, "A senha não confere")
        rr.foto("-2-senha-errada")
        d.clicar_abaixo(rr, "Senha de um gerente (para confirmar)")
        base.xdo("key", "ctrl+a")
        d.digitar("12345678")
        rr.clicar("Salvar")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Usuário criado"), 20)
        criado = d.tem_texto(t, "Usuário criado")
        rr.foto("-3-criado")
        bia_gerente = d.banco(loja, "SELECT COUNT(*) FROM usuario WHERE nome = 'Bia' AND gerente = 1")
        contas = d.banco(loja, "SELECT COUNT(*) FROM conta_evento WHERE tipo = 'criacao'")
        conferir("T5", "\"Tornar gerente\" cria a Bia gerente, com a conta dela",
                 pediu and errada and criado and bia_gerente == 1 and contas == contas_antes + 1,
                 f"pediu a senha {pediu}; a errada mostrada {errada}; criado {criado}; Bia gerente {bia_gerente}; "
                 f"criações de conta {contas_antes} → {contas}")
    finally:
        rr.fechar()


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"Falta o programa {p}")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t009-")
    os.makedirs(fotos, exist_ok=True)
    base.exigir_isolamento(TELA)  # T023 (parecer 115, B-1)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1920x1080x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    resultados, logs = {}, []

    # T022 (revisão 30): `certo` None é inconclusivo (o T8b sem o zbarimg).
    def conferir(codigo, nome, certo, detalhe=""):
        resultados[codigo] = (None if certo is None else bool(certo), nome, detalhe)

    try:
        if xvfb.poll() is not None:
            sys.exit(f"Xvfb não abriu na tela {TELA}")
        try:
            caixas_da_loja(fotos, logs, conferir)
            codigo_de_recuperacao(fotos, logs, conferir)
        except Exception as e:  # noqa: BLE001  (a falha conta e o roteiro segue para o fim)
            conferir("T0", "o roteiro chegou ao fim", False, repr(e))
        erros = [e for caminho in logs for e in tema.erros_de_script(caminho)]
        conferir("T4", f"zero TypeError/ReferenceError em {len(logs)} registros", not erros, "; ".join(erros[:5]))
    finally:
        xvfb.terminate()
        xvfb.wait()

    reprovado = inconclusivo = False
    for codigo in sorted(resultados):
        certo, nome, detalhe = resultados[codigo]
        marca = "?" if certo is None else "✔" if certo else "✘"
        print(f"  {marca} {codigo} {nome}" + ("" if certo else f" — {detalhe}"))
        if certo:
            print(f"      {detalhe}")
        reprovado |= certo is False
        inconclusivo |= certo is None
    certas = sum(1 for c in resultados.values() if c[0])
    print(f"\nRESULTADO: {certas} de {len(resultados)} conferências certas; fotos em {fotos}"
          + ("; INCONCLUSIVO" if inconclusivo and not reprovado else ""))
    sys.exit(1 if reprovado or len(resultados) != 10 else 2 if inconclusivo else 0)


if __name__ == "__main__":
    main()
