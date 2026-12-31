#!/usr/bin/env python3
"""Teste dos seis estados dos campos (0.9.18, ordem visual §6), nos três temas.

Abre o Rustinho de verdade numa tela virtual (Xvfb), no ambiente neutro dos
outros testes das telas, e mede as cores na tela (pixels da foto), com os
valores esperados lidos do próprio Tema.qml:

  E1. Normal: contorno de 1 px na cor de contorno do tema, sem nada em volta.
  E2. Preenchido: o mesmo contorno, com 2 px (024, T067: o fio engrossa, a cor não muda).
  E3. Focado: contorno magenta (Tema.foco) e brilho de foco em volta.
  E4. Validado: código de barras com o dígito certo fica com contorno verde
      e a marca de conferido; com o dígito errado, não.
  E5. Inválido: o NCM incompleto é recusado ao salvar; o campo recebe a luz
      magenta da pendência (T077) e a mensagem, e a luz continua depois do Tab,
      até o campo ser corrigido.
  N1–N3 (T087, dono 10/12: "Aceitar e marcar"): o código de barras que não é
      GTIN mostra a pílula verde "Cód.não-GTIN" ao lado do campo, NÃO é
      recusado (salva como veio) e a lista de Peças mostra a pílula ao lado
      do nome só da peça que tem código não-GTIN.
  E6. Desabilitado: o lucro das tabelas, para quem não vê custos (Bia, caixa,
      em Configurações › Vendas), fica apagado perto do nome da tabela, que
      está habilitado: o fundo, o contorno e a letra mais perto do painel. No
      cartão quase branco o fundo muda pouco; quem mostra é o contorno e a letra.
  E7. Nenhum TypeError/ReferenceError nos registros.

    python3 app/testes/telas_campos_estados.py [pasta para as fotos]
    RUSTINHO_TELA=:76 RUSTINHO_PROGRAMA=/caminho/rustinho python3 app/testes/telas_campos_estados.py

Precisa de: Xvfb, xdotool, ImageMagick (import) e Pillow. Sai com 0 se tudo
conferiu.
"""

import os
import shutil
import subprocess
import sys
import tempfile
import time

from PIL import Image

os.environ.setdefault("RUSTINHO_TELA", ":76")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_unidades as u  # noqa: E402
import tela_virtual  # noqa: E402

base, tema = u.base, u.tema
TELA = u.TELA
TEMAS = [t for t in os.environ.get("RUSTINHO_TEMAS", "dely,dely_noite,cerejeira,cerejeira_noite").split(",") if t]
GTIN_CERTO, GTIN_ERRADO = "7891234567895", "7891234567890"


def pixel(foto, rr, x, y, r=0):
    return tema.media(foto, *rr.ponto(x, y), r=r)


def perto(c, alvo, tol=34):
    return all(abs(a - b) <= tol for a, b in zip(c, tema.rgb(alvo) if isinstance(alvo, str) else alvo))


def mistura(cor, fundo, a):
    c, f = tema.rgb(cor), fundo
    return tuple(round(c[i] * a + f[i] * (1 - a)) for i in range(3))


def dist(a, b):
    return sum(abs(x - y) for x, y in zip(a, b))


def luz_da_guia(perto_da_borda, mais_longe, cores, nome_tema):
    # Guia.qml cobre o cartão com o véu e desenha anéis de 2 px. Às
    # distâncias 2 e 9, as forças são 0,85 × Tema.buscaLuzEm(1 e 9).
    # Conferir a mistura das três componentes e o alcance em cada tema.
    veu, opacidade, junto, longe = {
        "dely": ("#292621", .30, .64, .37),
        "dely_noite": ("#000000", .55, .80, .46),
        "cerejeira": ("#170017", .50, .85, .83),
        "cerejeira_noite": ("#170017", .50, .85, .64),
    }[nome_tema]
    base = mistura(veu, tema.rgb(cores["cartao"]), opacidade)
    return (perto(perto_da_borda, mistura(cores["buscaLuz"], base, junto), 15)
            and perto(mais_longe, mistura(cores["buscaLuz"], base, longe), 12))


def foco_no_rotulo(quadro, nome):
    focos = {(x, y) for x, y, t in quadro if t == "TESTE_ROTULO_COM_FOCO"}
    return len(focos) == 1 and any(t == nome and (x, y) in focos for x, y, t in quadro)


def medir(rr, nome_campo, sufixo):
    """(foto, borda, fora, painel, caixa): o meio do contorno de cima, 2 px
    fora dele (o brilho), o painel mais acima e o retângulo do campo.
    `medir.segunda` guarda a segunda linha do contorno: o miolo do campo no
    contorno de 1 px, a mesma cor da primeira no de 2 px."""
    g = u.geos(rr.textos())
    caixa = g.get(nome_campo + "Caixa")
    if not caixa:
        return None
    time.sleep(0.3)
    foto = rr.foto(sufixo)
    x, y, w, h = caixa
    # A linha de cima do contorno é a primeira do retângulo (o contorno de
    # 1 px é só ela; o de 2 px, ela e a seguinte).
    borda = pixel(foto, rr, x + w * 0.75, y + 0.2)
    medir.segunda = pixel(foto, rr, x + w * 0.75, y + 1.2)
    fora = pixel(foto, rr, x + w * 0.75, y - 2)
    painel = pixel(foto, rr, x + w * 0.75, y - 9)
    return foto, borda, fora, painel, caixa, g


def conexao_gravar(pasta):
    """Conexão para gravar no banco com o programa fechado. Os gatilhos da sincronização usam funções que o programa
    registra ao abrir; aqui, equivalentes simples (como a telas_beta_t009). Sem elas o UPDATE cai com "no such
    function: rustinho_id" (bateria tel87d, 10/12)."""
    import sqlite3
    import uuid
    from datetime import datetime, timezone
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    c.create_function("rustinho_id", 0, lambda: str(uuid.uuid4()))
    c.create_function("rustinho_agora", 0, lambda: datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%fZ"))
    c.create_function("rustinho_conexao", 0, lambda: 999999)
    c.create_function("rustinho_excecao_do_registro", 0, lambda: 0)
    c.create_function("rustinho_operacao", 0, lambda: None)
    c.create_function("normalizar", 1, lambda x: x)
    c.create_function("rustinho_historia", 3, lambda base, historia, base_da_base: None)
    return c


def ficha(modelo, fotos, res, nome_tema):
    cores = tema.cores_do_tema(nome_tema)
    pasta = tema.nova_loja(modelo, nome_tema)
    ids = {"FILTRO": None}
    import sqlite3
    c = conexao_gravar(pasta)
    ids["FILTRO"] = c.execute("SELECT id FROM produto WHERE nome = 'Filtro de óleo'").fetchone()[0]
    # E5: o NCM incompleto (3 números) é a recusa que deixa o campo vermelho.
    c.execute("UPDATE produto SET ncm = '123' WHERE id = ?", (ids["FILTRO"],))
    c.commit()
    c.close()
    rr = u.Rustinho(pasta, "TelaPeca", {"produtoId": ids["FILTRO"]}, fotos, f"{nome_tema}-ficha")
    campo = "campoCodigoBarras"
    try:
        rr.entrar("Ana")
        time.sleep(2)
        m = medir(rr, campo, "-1-normal")
        if not m:
            res.conferir(f"{nome_tema}: achei o código de barras", False, rr.saida)
            return
        foto, borda_n, fora_n, painel, caixa, g = m
        contorno, dentro_n = cores["contornoCampo"], medir.segunda
        res.conferir(f"E1 {nome_tema} normal: contorno de 1 px {contorno}",
                     perto(borda_n, contorno, 12) and not perto(dentro_n, contorno, 12) and dist(fora_n, painel) <= 24,
                     f"borda {tema.hx(borda_n)} dentro {tema.hx(dentro_n)} painel {tema.hx(painel)} fora {tema.hx(fora_n)}")
        # Focado: clica no campo.
        rr.clicar_em(caixa)
        time.sleep(0.6)
        _, borda_f, fora_f, painel_f, _, _ = medir(rr, campo, "-2-focado")
        brilho = mistura(cores["foco"], painel_f, 0.28)
        res.conferir(f"E3 {nome_tema} focado: contorno de foco {cores['foco']}", perto(borda_f, cores["foco"]),
                     tema.hx(borda_f))
        res.conferir(f"E3 {nome_tema} focado: brilho de foco em volta", perto(fora_f, brilho, 30) and dist(fora_f, painel_f) > 20,
                     f"fora {tema.hx(fora_f)}, esperado ≈ {tema.hx(brilho)} (painel {tema.hx(painel_f)})")
        # Preenchido: digita algo que não é código de barras completo e sai.
        base.xdo("type", "--delay", "40", "123")
        base.xdo("key", "Tab")
        time.sleep(0.6)
        _, borda_p, fora_p, painel_p, _, g = medir(rr, campo, "-3-preenchido")
        dentro_p = medir.segunda
        res.conferir(f"E2 {nome_tema} preenchido: o mesmo contorno, com 2 px",
                     perto(borda_p, contorno, 12) and perto(dentro_p, contorno, 12) and dist(fora_p, painel_p) <= 24
                     and campo + "Valido" not in g,
                     f"preenchido {tema.hx(borda_p)} e {tema.hx(dentro_p)} × normal {tema.hx(borda_n)} (painel {tema.hx(painel_p)})")
        # Validado: o código de barras certo.
        rr.clicar_em(caixa)
        base.xdo("key", "ctrl+a")
        base.xdo("type", "--delay", "40", GTIN_CERTO)
        base.xdo("key", "Tab")
        time.sleep(0.6)
        _, borda_v, _, painel_v, _, g = medir(rr, campo, "-4-validado")
        verde = tema.cores_do_tema(nome_tema)["verdeEscuro"]
        res.conferir(f"E4 {nome_tema} validado: contorno verde {verde} e a marca de conferido",
                     perto(borda_v, verde) and campo + "Valido" in g, f"borda {tema.hx(borda_v)}")
        # N1 (T087, revisão de 10/12): o GTIN válido nunca leva a pílula (um "pílula sempre visível" passaria só com
        # o N1 de baixo).
        res.conferir(f"N1 {nome_tema}: GTIN válido sem a pílula Cód.não-GTIN", "naoGtinFicha" not in g,
                     str(g.get("naoGtinFicha")))
        # O dígito errado não fica verde (até salvar, fica só preenchido).
        rr.clicar_em(caixa)
        base.xdo("key", "ctrl+a")
        base.xdo("type", "--delay", "40", GTIN_ERRADO)
        base.xdo("key", "Tab")
        time.sleep(0.6)
        _, borda_e, _, _, _, g = medir(rr, campo, "-5-digito-errado")
        res.conferir(f"E4 {nome_tema}: dígito errado não fica verde", not perto(borda_e, verde, 20) and campo + "Valido" not in g,
                     tema.hx(borda_e))
        # N1 (T087): o dígito errado mostra a pílula no canto inferior direito do campo.
        pilula = g.get("naoGtinFicha")
        cx_e = g.get(campo + "Caixa")
        res.conferir(f"N1 {nome_tema}: pílula Cód.não-GTIN abaixo do campo, alinhada à direita",
                     bool(pilula and cx_e) and abs(pilula[0] + pilula[2] - cx_e[0] - cx_e[2]) <= 1
                     and pilula[0] >= cx_e[0] and 0 <= pilula[1] - cx_e[1] - cx_e[3] <= 12
                     and any(t == "Cód.não-GTIN" for _, _, t in rr.textos()),
                     f"pílula {pilula} campo {cx_e}")
        # N1 (revisão de 10/12): enquanto digita (campo com o foco) a pílula não aparece.
        rr.clicar_em(caixa)
        time.sleep(0.6)
        g_foco = u.geos(rr.textos())
        res.conferir(f"N1 {nome_tema}: sem a pílula enquanto digita", "naoGtinFicha" not in g_foco,
                     str(g_foco.get("naoGtinFicha")))
        base.xdo("key", "Tab")
        time.sleep(0.6)
        # Inválido: o NCM incompleto é recusado ao salvar (e a notificação no topo pode descer o
        # conteúdo; aguarda a mensagem aparecer e a geometria do campo estabilizar após a descida).
        campo_i = "campoNcm"
        base.xdo("key", "F2")
        fim_e5 = time.time() + 12
        ultima_cx = None
        estavel = 0
        textos_e5 = []
        while time.time() < fim_e5:
            tx = rr.textos()
            textos_e5 = [t for _, _, t in tx]
            tem_msg = any("NCM incompleto" in t or "O NCM tem 8 números" in t for t in textos_e5)
            g_tmp = u.geos(tx)
            cx = g_tmp.get(campo_i + "Caixa")
            mov_parado = any(t == "TESTE_MOVIMENTO_ATIVO:0" for t in textos_e5)
            if tem_msg and mov_parado and cx is not None:
                if cx == ultima_cx:
                    estavel += 1
                    if estavel >= 3:
                        break
                else:
                    ultima_cx = cx
                    estavel = 0
            time.sleep(0.35)
        m_i = medir(rr, campo_i, "-6-invalido")
        if not m_i:
            res.conferir(f"E5 {nome_tema}: achei o campo do NCM", False, rr.saida)
            return
        _, borda_i, fora_i, painel_i, _, _ = m_i
        quadro = rr.textos()
        textos = [t for _, _, t in quadro]
        # T077: o campo da pendência recebe o foco e a luz da guia, com a mensagem embaixo.
        # O contorno da luz é o da barra de pesquisa (Tema.buscaBorda no Guia.qml), que no roxo é diferente do
        # Tema.foco do campo focado.
        luz = cores["buscaBorda"]
        res.conferir(f"E5 {nome_tema} inválido: o NCM recebe a luz da pendência e a mensagem",
                     foco_no_rotulo(quadro, "NCM") and perto(borda_i, luz)
                     and luz_da_guia(fora_i, painel_i, cores, nome_tema)
                     and any("O NCM tem 8 números" in t for t in textos),
                     f"borda {tema.hx(borda_i)} fora {tema.hx(fora_i)} painel {tema.hx(painel_i)}")
        # T077: a luz fica no campo que falta até ele ser preenchido; sair dele com o Tab não a apaga nem tira a
        # mensagem (o contorno vermelho fica por baixo da luz).
        base.xdo("key", "Tab")
        time.sleep(1.2)
        m_v = medir(rr, campo_i, "-6b-invalido-sem-foco")
        borda_v2 = m_v[1] if m_v else (0, 0, 0)
        fora_v2 = m_v[2] if m_v else (0, 0, 0)
        quadro_v = rr.textos()
        textos_v = [t for _, _, t in quadro_v]
        res.conferir(f"E5 {nome_tema} inválido: fora do foco, a luz continua até corrigir",
                     bool(m_v) and foco_no_rotulo(quadro_v, "CEST") and perto(borda_v2, luz)
                     and luz_da_guia(fora_v2, m_v[3], cores, nome_tema)
                     and any("O NCM tem 8 números" in t for t in textos_v),
                     f"borda {tema.hx(borda_v2)} fora {tema.hx(fora_v2)}")
        # N2 (T087): o código de barras não-GTIN não é recusado (nenhuma mensagem dele).
        res.conferir(f"N2 {nome_tema}: o código não-GTIN não é recusado ao salvar",
                     not any("Código de barras inválido" in t for t in textos_e5 + textos), "")
        # Corrige o NCM e salva: o código fica guardado como veio.
        rr.clicar_em(u.geos(rr.textos_para_clicar())[campo_i + "Caixa"])
        limite = time.monotonic() + 5
        while not foco_no_rotulo(rr.textos(), "NCM"):
            if time.monotonic() >= limite:
                raise AssertionError(f"E5 {nome_tema}: o NCM não recebeu o foco para correção")
            time.sleep(.1)
        base.xdo("key", "ctrl+a")
        base.xdo("type", "--delay", "40", "84212300")
        limite = time.monotonic() + 5
        while True:
            quadro_ok = rr.textos()
            caixas = u.geos(quadro_ok)
            sem_aviso = not any("O NCM tem 8 números" in t or "NCM incompleto" in t for _, _, t in quadro_ok)
            luzes = [v for k, v in caixas.items() if k.startswith("luzGuia")]
            salvar = [(x, y) for x, y, t in quadro_ok if t == "Salvar"]
            corrigido = (campo_i + "Caixa" in caixas and sem_aviso and len(luzes) == 1
                         and any(t == "TESTE_GUIA:Pronto. Agora toque em Salvar (F2)." for _, _, t in quadro_ok)
                         and any(abs(x - lx - w / 2) <= 1 and abs(y - ly - h / 2) <= 1
                                 for lx, ly, w, h in luzes for x, y in salvar))
            if corrigido or time.monotonic() >= limite:
                break
            time.sleep(.1)
        res.conferir(f"E5 {nome_tema}: corrigir o NCM apaga o erro e leva a luz a Salvar", corrigido,
                     rr.foto("-6c-corrigido"))
        base.xdo("key", "F2")
        guardado = None
        fim_n2 = time.time() + 10
        while time.time() < fim_n2:
            c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
            guardado = c.execute("SELECT codigo_barras, ncm FROM produto WHERE id = ?", (ids["FILTRO"],)).fetchone()
            c.close()
            if guardado == (GTIN_ERRADO, "84212300"):
                break
            time.sleep(0.4)
        rr.foto("-7-salvo")
        res.conferir(f"N2 {nome_tema}: salvou o código não-GTIN como veio e o NCM corrigido",
                     guardado == (GTIN_ERRADO, "84212300"),
                     str(guardado))
    finally:
        rr.fechar()
        shutil.rmtree(pasta, ignore_errors=True)


def lista_nao_gtin(modelo, fotos, res, nome_tema):
    """N3 (T087): na lista de Peças, a pílula verde só na peça de código não-GTIN."""
    pasta = tema.nova_loja(modelo, nome_tema)
    c = conexao_gravar(pasta)
    c.execute("UPDATE produto SET codigo_barras = ''")
    c.execute("UPDATE produto SET codigo_barras = 'ABC-12345' WHERE nome = 'Filtro de óleo'")
    outra = c.execute("SELECT nome FROM produto WHERE nome <> 'Filtro de óleo' AND tipo = 'produto' AND ativo = 1 ORDER BY id LIMIT 1").fetchone()[0]
    c.execute("UPDATE produto SET codigo_barras = ? WHERE nome = ?", (GTIN_CERTO, outra))
    c.commit()
    c.close()
    rr = u.Rustinho(pasta, "TelaPecas", {}, fotos, f"{nome_tema}-lista-nao-gtin")
    try:
        rr.entrar("Ana")
        time.sleep(2.5)
        tx = rr.textos()
        rr.foto("-lista")
        pilulas = [(x, y) for x, y, t in tx if t.startswith("GEO:naoGtinLinha:")]
        filtro = [(x, y) for x, y, t in tx if t == "Filtro de óleo"]
        da_outra = [(x, y) for x, y, t in tx if t == outra]
        ok = (len(pilulas) == 1 and len(filtro) == 1 and abs(pilulas[0][1] - filtro[0][1]) <= 14
              and pilulas[0][0] > filtro[0][0] and len(da_outra) == 1
              and all(abs(y - da_outra[0][1]) > 14 for _, y in pilulas))
        res.conferir(f"N3 {nome_tema}: pílula Cód.não-GTIN só ao lado do nome da peça não-GTIN", ok,
                     f"pílulas {pilulas} filtro {filtro} {outra} {da_outra}")
    finally:
        rr.fechar()
        shutil.rmtree(pasta, ignore_errors=True)


def medir_apagado(foto, ponto, caixa, painel):
    """(fundo, contorno, letra): a distância de cada um até a cor do painel. A letra é o ponto mais distante do miolo."""
    x, y, w, h = caixa
    im = Image.open(foto).convert("RGB")
    x0, y0 = ponto(x + 4, y + 5)
    x1, y1 = ponto(x + w - 4, y + h - 5)
    letra = max(dist(im.getpixel((px, py)), painel) for px in range(int(x0), int(x1)) for py in range(int(y0), int(y1)))
    return (dist(tema.media(foto, *ponto(x + w / 2, y + 6), r=1), painel),
            dist(tema.media(foto, *ponto(x + w * 0.75, y + 0.2), r=0), painel), letra)


def fica_apagado(medida, habilitado):
    """Os três mais perto do painel que no campo habilitado, o contorno e a letra com folga."""
    return (medida[0] < habilitado[0] and medida[1] + 40 < habilitado[1] and medida[2] + 100 < habilitado[2])


def desabilitado(modelo, fotos, res, nome_tema):
    pasta = tema.nova_loja(modelo, nome_tema)
    rr = u.Rustinho(pasta, "TelaConfiguracoes", {"secao": "vendas"}, fotos, f"{nome_tema}-desabilitado")
    try:
        rr.entrar("Bia")
        time.sleep(2)
        # Caixa: as configurações da loja pedem a senha do gerente para
        # consultar (D-10); depois, Vendas, com o lucro das tabelas desligado
        # para quem não vê custos.
        if any(t == "Liberar" for _, _, t in rr.textos()):
            base.xdo("type", "--delay", "60", base.SENHA["Ana"])
            base.xdo("key", "Return")
            time.sleep(1.5)
        rr.clicar("Vendas")
        # OLHO-1 (25/11/2026): com o olho fechado, o lucro sugerido some com o título;
        # o estado "desabilitado" se confere com o olho aberto.
        time.sleep(1)
        if rr.clicar("Mostrar valores"):
            time.sleep(1)
        time.sleep(1.5)
        g = u.geos(rr.textos())
        lucro, nome = g.get("campoLucroTabelaCaixa"), g.get("campoNomeTabelaCaixa")
        if not (lucro and nome):
            res.conferir(f"E6 {nome_tema}: achei os campos das tabelas", False, rr.saida)
            return
        foto = rr.foto("-tabelas")
        painel = pixel(foto, rr, lucro[0] + lucro[2] / 2, lucro[1] - 9, r=1)
        medida_l = medir_apagado(foto, rr.ponto, lucro, painel)
        medida_n = medir_apagado(foto, rr.ponto, nome, painel)
        res.conferir(f"E6 {nome_tema} desabilitado: o lucro (só o gerente) fica apagado, mais perto do painel",
                     fica_apagado(medida_l, medida_n),
                     f"(fundo, contorno, letra) lucro {medida_l} nome {medida_n} painel {tema.hx(painel)}; foto {foto}")
    finally:
        rr.fechar()
        shutil.rmtree(pasta, ignore_errors=True)


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(u.PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({u.PROGRAMA})")
    if TELA in (":0", ":1"):
        sys.exit(f"tela {TELA} recusada: use uma tela virtual")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-campos-")
    os.makedirs(fotos, exist_ok=True)
    modelo = tempfile.mkdtemp(prefix="rustinho-loja-campos-modelo-")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    res = tema.Resultado()
    try:
        if xvfb.poll() is not None:
            sys.exit(f"o Xvfb não abriu na tela {TELA} (ocupada?)")
        base.montar_loja(modelo)
        for nome_tema in TEMAS:
            ficha(modelo, fotos, res, nome_tema)
            lista_nao_gtin(modelo, fotos, res, nome_tema)
            desabilitado(modelo, fotos, res, nome_tema)
        erros = [f for f in os.listdir(fotos) if f.endswith(".log")
                 and any(e in open(os.path.join(fotos, f), errors="replace").read() for e in ("TypeError", "ReferenceError"))]
        res.conferir("E7 nenhum TypeError/ReferenceError nos registros", not erros, ", ".join(erros))
    finally:
        xvfb.terminate()
        xvfb.wait(10)
        shutil.rmtree(modelo, ignore_errors=True)
    print(f"\n{res.ok} conferências certas, {len(res.falhas)} com falha. Fotos em {fotos}")
    for f in res.falhas:
        print("  ✘ " + f)
    sys.exit(0 if not res.falhas else 1)


if __name__ == "__main__":
    main()
