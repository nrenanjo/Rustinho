#!/usr/bin/env python3
"""T014 (0.9.19-dev.2, protocolo 4): a entrada de caixa por convite e a segurança
dos caixas, nas telas de verdade, com dois caixas conversando pela rede.

Um dos caixas é o Rustinho de verdade (na tela virtual); o outro é feito pelo
núcleo, pelos mesmos comandos das telas (`nucleo/tests/lojas_de_teste.rs`:
`servir_loja_p4`, `entrar_por_convite_p4`, `montar_loja_p4`). Eles conversam
com este roteiro por arquivos numa pasta de troca.

Caixa novo na tela:
  P1  Juntar este caixa mostra o código deste caixa (12 caracteres);
  P2  e não pede a senha da rede;
  P2b (T023; parecer 115, M-1) o "Entrar na loja" chega ao comando do núcleo
      com o convite e o endereço: um convite de formato certo e um endereço sem
      ninguém param na conexão, com a frase do núcleo no campo (não a frase
      segura do comando desconhecido). A entrada de verdade, com a loja servida
      por outro Rustinho sem âncoras de teste, é dívida declarada da T023.
Loja na tela (o gerente aprova; o caixa novo é o núcleo):
  P3  Configurações › Caixas da loja › Segurança dos caixas: o convite pede a
      senha do gerente, gera texto e QR com validade, e o caixa novo entra;
  P4  Retirar o caixa novo pede a senha do gerente, registra o motivo e deixa o
      caixa retirado (o texto diz "por um gerente", sem motivo vazio; T022), sem readmissão;
  P5  a configuração não oferece senha da rede, convivência, liberação de lugar
      ou readmissão;
  P6  M-28: a senha nova do gerente com 3 caracteres é recusada, com a
      recomendação de uma senha maior, e com 4 a troca dá certo;
  P7  nenhum TypeError/ReferenceError nos registros;
  P8  retirada do cargo com outro caixa desligado, confirmação na volta e
      recusa da senha de quem virou caixa ao consultar a comissão de outra pessoa.

O que isto NÃO prova: o QR lido por uma câmera (o celular está fora do escopo),
nem o Windows (CI), nem dois Rustinhos de verdade ao mesmo tempo (as duas
instâncias usariam a mesma porta 47810 na mesma rede; um lado é o núcleo).

    python3 app/testes/telas_dev2_protocolo4.py [pasta para as fotos]

Precisa de: Xvfb, xdotool, ImageMagick (import), cargo. Sai com 0 se aprovado.
"""

import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

os.environ.setdefault("RUSTINHO_TELA", ":68")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_unidades as u  # noqa: E402  (traz o ambiente neutro e o Rustinho conferido)
import _aux_nucleo  # noqa: E402
import tela_virtual  # noqa: E402

base, tema = u.base, u.tema
base.SENHA["Ana"] = "12345678"
TELA = u.TELA

CODIGO = re.compile(r"^[A-Z2-9]{4}-[A-Z2-9]{4}-[A-Z2-9]{4}$")
CONVITE = re.compile(r"^[A-HJ-NP-Z2-9]{5}(-[A-HJ-NP-Z2-9]{1,5}){5}$")
NOME_NOVO = "Caixa Novo"


def textos_limpos(textos):
    return [t for _, _, t in textos if not t.startswith(("GEO:", "RET:", "TOQUE:", "TESTE_"))]


def tem_texto(textos, trecho):
    return any(base.simples(trecho) in base.simples(t) for t in textos_limpos(textos))


def esperar(rr, condicao, segundos=30):
    fim = time.time() + segundos
    while True:
        t = rr.textos()
        if condicao(t) or time.time() > fim:
            return t
        time.sleep(0.5)


def esperar_arquivo(pasta, nome, segundos):
    fim = time.time() + segundos
    while time.time() < fim:
        caminho = os.path.join(pasta, nome)
        if os.path.exists(caminho):
            with open(caminho, encoding="utf-8") as f:
                return f.read().strip()
        time.sleep(0.3)
    return None


def escrever(pasta, nome, texto):
    tmp = os.path.join(pasta, "." + nome + ".novo")
    with open(tmp, "w", encoding="utf-8") as f:
        f.write(texto)
    os.replace(tmp, os.path.join(pasta, nome))


def trazer_a_vista(rr, texto, comeca=False):
    """Rola a tela (roda do mouse no meio da janela) até `texto` ficar dentro da janela;
    devolve True quando está à vista. A tela de verdade é rolável: quem usa rola."""
    for _ in range(25):
        _, _, _, altura = tema.janela_do_rustinho()
        ts = rr.textos()
        pos = [(x, y) for x, y, t in ts
               if base.simples(t) == base.simples(texto) or (comeca and base.simples(t).startswith(base.simples(texto)))]
        if not pos:
            return False
        x, y = pos[0]
        # 0.9.20: o vão dos avisos esconde uma parte da tela, e a pessoa os fecha.
        if base.atras_dos_avisos(ts, x, y) and rr.fechar_avisos():
            continue
        if 90 < y < altura - 70:
            return True
        # 016 (bateria tel78a, 10/12): os botões do topo (TopoComSeta, item 5) ficam na faixa do título, acima de
        # y=90, e não rolam: dentro deles, o texto já está à vista (rolar não o traria para baixo).
        topo = u.geos(ts).get("acoesDoTopo")
        if topo is not None and topo[0] <= x <= topo[0] + topo[2] and topo[1] <= y <= topo[1] + topo[3]:
            return True
        px, py = rr.ponto(400, altura // 2)
        base.xdo("mousemove", str(px), str(py), "click", "--repeat", "3", "5" if y >= altura - 70 else "4")
        time.sleep(0.5)
    return False


def abrir_assunto_caixas(rr, assunto):
    """As abas ficam fixas e podem cobrir o link mesmo dentro da janela."""
    esperar(rr, lambda t: assunto in textos_limpos(t))
    for _ in range(15):
        t = rr.textos_para_clicar()
        area = u.geos(t).get("rolagemDasConfiguracoes")
        ponto = next(((x, y) for x, y, s in t if s == assunto), None)
        if not area or not ponto:
            return False
        x, y = ponto
        if base.atras_dos_avisos(t, x, y) and rr.fechar_avisos():
            continue
        if not any(s == f"RECORTE:{x},{y}" for _, _, s in t):
            return rr.clicar(assunto)
        px, py = rr.ponto(x, area[1] + area[3] // 2)
        base.xdo("mousemove", str(px), str(py), "click", "--repeat", "2", "4" if y < area[1] else "5")
        time.sleep(0.5)
    return False


def clicar_ultimo(rr, texto):
    """Clica no último texto igual (o de cima de tudo: o botão da janelinha aberta)."""
    ts = rr.textos_para_clicar()
    achados = [(x, y) for x, y, t in ts if base.simples(t) == base.simples(texto)]
    if not achados:
        return False
    if base.atras_dos_avisos(ts, *achados[-1]) and rr.fechar_avisos():
        return clicar_ultimo(rr, texto)
    px, py = rr.ponto(*achados[-1])
    base.xdo("mousemove", str(px), str(py), "click", "1")
    return True


def clicar_abaixo(rr, rotulo, dy=30):
    """Só autoriza a digitação se o editor deste rótulo ficou com o foco."""
    def alvo(textos):
        posicoes = [(x, y) for x, y, t in textos if base.simples(t) == base.simples(rotulo)]
        if not posicoes:
            return None
        x, y = posicoes[-1]
        _, _, largura, altura = tema.janela_do_rustinho()
        if not (0 <= x < largura and 0 <= y + dy < altura):
            return None
        if any(t == f"RECORTE:{x},{y}" for _, _, t in textos):
            return None
        return x, y + dy

    ponto = alvo(rr.textos())
    if not ponto and trazer_a_vista(rr, rotulo):
        ponto = alvo(rr.textos())
    if not ponto:
        return False
    px, py = rr.ponto(*ponto)
    base.xdo("mousemove", str(px), str(py), "click", "1")

    def recebeu_foco(textos):
        pos = alvo(textos)
        return pos is not None and (pos[0], pos[1] - dy, "TESTE_ROTULO_COM_FOCO") in textos

    return recebeu_foco(esperar(rr, recebeu_foco, 2))


def digitar(texto):
    base.xdo("type", "--delay", "40", texto)


def banco(pasta, sql, *p):
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    try:
        return c.execute(sql, p).fetchone()[0]
    finally:
        c.close()


def parar(processo):
    if processo is None:
        return
    try:
        processo.wait(timeout=30)
    except subprocess.TimeoutExpired:
        processo.kill()
        processo.wait()


def caixa_novo_na_tela(fotos, logs, conferir):
    """P1 e P2: a tela da Beta mostra o código e não pede senha de rede."""
    novo = tempfile.mkdtemp(prefix="rustinho-p4-novo1-")
    rr = None
    try:
        rr = u.Rustinho(novo, "TelaInicio", {}, fotos, "p1_caixa_novo")
        logs.append(rr.saida)
        t = esperar(rr, lambda x: any(base.simples(tx).startswith("juntar este computador") for tx in textos_limpos(x)))
        if not rr.clicar("Juntar este computador", comeca=True):
            conferir("P1", "Juntar mostra o código e não pede a senha da rede", False,
                     f"não medido: sem as boas-vindas (veja {rr.saida})")
            return
        t = esperar(rr, lambda x: any(CODIGO.match(tx) for tx in textos_limpos(x)), 40)
        rr.foto("-1-codigo")
        codigos = [tx for tx in textos_limpos(t) if CODIGO.match(tx)]
        conferir("P1", "Juntar mostra o código e não pede a senha da rede",
                 len(codigos) == 1 and tem_texto(t, "Mostre este código ao gerente"),
                 f"códigos {codigos}; instrução ao gerente {tem_texto(t, 'Mostre este código ao gerente')}")
        sem_senha = not tem_texto(t, "Senha da rede")
        conferir("P2", "Juntar não pede senha de rede na Beta", sem_senha,
                 f"campo/aviso de senha da rede presente: {not sem_senha}")
        # P2b (T023; parecer 115, M-1, a alternativa mínima): o "Entrar na loja" da TelaJuntar chega ao comando do
        # núcleo (`p4_juntar_com_convite`) com o convite e o endereço. Um convite de formato certo e um endereço sem
        # ninguém (127.0.0.1:9, na rede isolada) passam da leitura e param na conexão: a tela continua no Juntar, com a
        # frase do núcleo num dos campos, e não com a frase segura do comando desconhecido. A entrada de verdade, com a
        # loja servida por outro Rustinho sem âncoras de teste, é dívida declarada (`evidencias/T023_consertos/`).
        time.sleep(0.5)
        digitar("ABCDE-FGHJK-LMNPQ-RSTUV-WXYZ2-3")
        if not rr.clicar("Aparece junto do convite.", comeca=True):
            conferir("P2b", "o Entrar na loja chega ao núcleo com o convite e o endereço", False, "sem o campo do endereço")
            return
        time.sleep(0.3)
        digitar("127.0.0.1:9")
        rr.foto("-2-convite")
        base.xdo("key", "Return")
        frase_segura = "Não deu certo agora. Tente de novo"
        antes = set(textos_limpos(t))

        def novos(x):
            # Os textos que apareceram depois do Enter (o erro do campo), sem a espera e sem o que já estava lá.
            return [tx for tx in textos_limpos(x) if tx not in antes and not base.simples(tx).startswith("entrando")
                    and tx not in ("ABCDE-FGHJK-LMNPQ-RSTUV-WXYZ2-3", "127.0.0.1:9")]

        # A espera "Entrando na loja…" some e fica o erro no campo (o convite ou o endereço), na mesma tela.
        t = esperar(rr, lambda x: not tem_texto(x, "Entrando na loja") and bool(novos(x)), 90)
        rr.foto("-3-recusado")
        vivo = rr.p.poll() is None
        no_juntar = tem_texto(t, "Mostre este código ao gerente")
        segura = tem_texto(t, frase_segura)
        erro_do_nucleo = novos(t)
        conferir("P2b", "o Entrar na loja chega ao núcleo com o convite e o endereço (para na conexão, sem frase segura)",
                 vivo and no_juntar and not segura and bool(erro_do_nucleo),
                 f"vivo {vivo}; no Juntar {no_juntar}; frase segura (comando desconhecido) {segura}; "
                 f"frase do núcleo {erro_do_nucleo}")
    finally:
        if rr is not None:
            rr.fechar()
        shutil.rmtree(novo, ignore_errors=True)


def preencher_primeira_loja(rr, nome_loja):
    """O Enter acompanha o formulário, inclusive quando o próximo campo precisa rolar."""
    t = esperar(rr, lambda x: tem_texto(x, "Nome da loja"), 30)
    if not tem_texto(t, "Nome da loja") or not clicar_abaixo(rr, "Nome da loja"):
        raise RuntimeError("a tela de boas-vindas não abriu para criar a loja")
    for valor in (nome_loja, "", "Ana", base.SENHA["Ana"], base.SENHA["Ana"]):
        if valor:
            digitar(valor)
        base.xdo("key", "Return")
        time.sleep(0.45)


def inicio_com_ana(textos):
    # A saudação e o nome são dois textos, inclusive quando o nome fica embaixo.
    rotulos = {base.simples(tx) for tx in textos_limpos(textos)}
    return "ana" in rotulos and bool(rotulos & {"bom dia,", "boa tarde,", "boa noite,"})


def preparar_loja_pela_tela(loja, fotos, logs):
    """Cria a fixture pelo mesmo binário/runtime que será testado.

    `montar_loja_p4` roda dentro de um binário de teste do núcleo e sela a conta
    de gerente com as âncoras de teste. A aplicação normal não pode abrir esse
    cofre; por isso o roteiro cria a loja pela tela real.
    """
    rr = u.Rustinho(loja, "TelaInicio", {}, fotos, "p3_criar_loja")
    logs.append(rr.saida)
    try:
        preencher_primeira_loja(rr, "Loja do Gerente")
        t = esperar(rr, lambda x: tem_texto(x, "Anotei"), 40)
        if not tem_texto(t, "Anotei") or not rr.clicar("Anotei"):
            raise RuntimeError("não apareceu a confirmação do código da loja")
        # 0.9.20: a saudação fica à vista em volta do vão. O "Anotei" valeu quando a janelinha do código sai da tela.
        t = esperar(rr, lambda x: inicio_com_ana(x) and not tem_texto(x, "Anotei"), 30)
        if not inicio_com_ana(t) or tem_texto(t, "Anotei"):
            raise RuntimeError("a criação da loja não chegou ao Início com Ana")
    finally:
        rr.fechar()

    rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "caixas"}, fotos, "p3_ligar_troca")
    logs.append(rr.saida)
    try:
        rr.entrar("Ana")
        t = esperar(rr, lambda x: tem_texto(x, "Trocar dados com os outros caixas"), 30)
        if not tem_texto(t, "Trocar dados com os outros caixas"):
            raise RuntimeError("a seção de caixas não abriu após restaurar a sessão local")
        if not rr.clicar("Trocar dados com os outros caixas"):
            raise RuntimeError("controle para ligar a troca não encontrado")
        # 0.9.20: marcar abre o vão com "Não salvo", e o clique dado enquanto a tela se parte é descartado (N6).
        t = rr.esperar_vao(lambda x: base.pilula_no_vao(x, "Não salvo") == "")
        if base.pilula_no_vao(t, "Não salvo"):
            raise RuntimeError(f"o \"Não salvo\" não abriu no vão: {base.pilula_no_vao(t, 'Não salvo')}")
        if not rr.clicar("Salvar sincronização"):
            raise RuntimeError("botão para salvar a troca não encontrado")
        t = esperar(rr, lambda x: tem_texto(x, "Sincronização ligada"), 30)
        if not tem_texto(t, "Sincronização ligada"):
            raise RuntimeError("a troca de dados não foi ligada pela tela")
        t = rr.esperar_vao(lambda x: base.pilula_no_vao(x, "Sincronização ligada") == "")
        if base.pilula_no_vao(t, "Sincronização ligada") or base.pilula_com(t, "Não salvo"):
            raise RuntimeError(f"o aviso no vão: {base.pilula_no_vao(t, 'Sincronização ligada') or 'o Não salvo ficou'}")
    finally:
        rr.fechar()


def loja_na_tela(fotos, logs, conferir):
    """P3 a P6: a loja é o Rustinho de verdade (o gerente aprova); o caixa novo é o núcleo."""
    import telas_comissao_016 as comissao

    troca = tempfile.mkdtemp(prefix="rustinho-p4-troca2-")
    loja = tempfile.mkdtemp(prefix="rustinho-p4-loja2-")
    novo = tempfile.mkdtemp(prefix="rustinho-p4-novo2-")
    preparar_loja_pela_tela(loja, fotos, logs)
    pessoa = comissao.criar_gerente(loja, fotos, logs)
    saida = open(os.path.join(fotos, "entrar_por_convite_p4.log"), "w")
    caixa = None
    rr = None
    try:
        # O motor do Rustinho torna a loja a raiz ao começar; a tela lê a situação ao abrir.
        rr = u.Rustinho(loja, "TelaInicio", {}, fotos, "p3_loja_raiz")
        logs.append(rr.saida)
        fim = time.time() + 90
        while time.time() < fim:
            try:
                raiz_pronta = banco(loja, "SELECT COUNT(*) FROM loja_raiz WHERE id = 1") > 0
            except sqlite3.OperationalError as erro:
                if "schema has changed" not in str(erro).lower():
                    raise
                time.sleep(0.2)
                continue
            if raiz_pronta:
                break
            time.sleep(0.5)
        rr.fechar()
        rr = None
        rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "caixas"}, fotos, "p3_loja")
        logs.append(rr.saida)
        rr.entrar("Ana")
        caixa = _aux_nucleo.iniciar("lojas_de_teste", "entrar_por_convite_p4",
                                    {"RUSTINHO_LOJA_TESTE": novo, "RUSTINHO_P4_TROCA": troca,
                                     "RUSTINHO_P4_ENDERECO": "127.0.0.1:47810"},
                                    raiz=base.RAIZ, saida=saida)
        codigo = esperar_arquivo(troca, "codigo.txt", 120)
        t = esperar(rr, lambda x: tem_texto(x, "Este caixa é aprovado na loja"), 30)
        if not codigo or not tem_texto(t, "Este caixa é aprovado na loja"):
            rr.foto("-0-sem-aprovacao")
            conferir("P3", "o gerente gera o convite na tela e o caixa novo entra com ele", False,
                     f"não medido: código {codigo}; a loja aprovada na tela: {tem_texto(t, 'Este caixa é aprovado na loja')}")
            return
        if not abrir_assunto_caixas(rr, "Aprovar caixa novo"):
            conferir("P3", "abrir Aprovar caixa novo", False)
            return
        esperar(rr, lambda x: tem_texto(x, "Gerar convite"))
        trazer_a_vista(rr, "Gerar convite")
        rr.clicar("Aparece na tela dele. Ex.: 4F2K-9QXA-7MPC")
        time.sleep(0.3)
        digitar(codigo)
        rr.clicar("Ex.: Caixa 2")
        time.sleep(0.3)
        digitar(NOME_NOVO)
        rr.clicar("Gerar convite")
        pedido_senha = esperar(rr, lambda x: tem_texto(x, "Senha do gerente"), 15)
        pediu_senha = tem_texto(pedido_senha, "Senha do gerente")
        senha_enviada = False
        if pediu_senha and clicar_abaixo(rr, "Senha do gerente"):
            digitar("12345678")
            senha_enviada = rr.clicar("Confirmar")
        if not senha_enviada:
            conferir("P3", "o convite pede a senha do gerente", False,
                     f"pedido exibido {pediu_senha}; senha enviada {senha_enviada}")
            return
        # O texto pode aparecer um quadro antes da imagem. Conferir os dois na mesma leitura,
        # com o cartão inteiro à vista, inclusive em 1280 × 760.
        t = esperar(rr, lambda x: any(CONVITE.match(tx) for tx in textos_limpos(x))
                    and "qrDoConvite" in u.geos(x), 30)
        trazer_a_vista(rr, "Anular este convite")
        t = rr.textos()
        rr.foto("-1-convite")
        convites = [tx for tx in textos_limpos(t) if CONVITE.match(tx)]
        qr = [tx for _, _, tx in t if tx.startswith("GEO:qrDoConvite:")]
        areas = u.geos(t)
        x, y, largura, altura = areas.get("qrDoConvite", (0, 0, 0, 0))
        esq, topo, w, h = areas.get("rolagemDasConfiguracoes", (0, 0, 0, 0))
        _, _, largura_janela, altura_janela = tema.janela_do_rustinho()
        qr_ok = (len(qr) == 1 and largura > 100 and altura > 100
                 and max(0, esq) <= x <= min(largura_janela, esq + w) - largura
                 and max(0, topo) <= y <= min(altura_janela, topo + h) - altura)
        validade = tem_texto(t, "Vale até")
        if len(convites) != 1:
            conferir("P3", "o gerente gera o convite na tela e o caixa novo entra com ele", False,
                     f"convites na tela {convites}; QR {qr}")
            return
        escrever(troca, "convite.txt", convites[0])
        entrou = esperar_arquivo(troca, "entrou.txt", 90)
        puxou = esperar_arquivo(troca, "puxou.txt", 90)
        aprovado = banco(loja, "SELECT COUNT(*) FROM auditoria WHERE acao = 'aprovar_caixa'")
        conferir("P3", "o convite pede a senha e o caixa novo entra com ele",
                 pediu_senha and senha_enviada and entrou == "ok" and puxou == "ok" and qr_ok and validade and aprovado == 1,
                 f"entrou {entrou}; puxou {puxou}; QR {qr}; validade {validade}; aprovações auditadas {aprovado}")

        # P8. O outro caixa precisa ter conhecido a gerente antes de ficar fora do ar.
        rr.fechar()
        rr = None
        try:
            if entrou != "ok" or puxou != "ok":
                raise RuntimeError("o caixa novo não completou a primeira troca")
            escrever(troca, "fim.txt", "fim")
            if caixa.wait(timeout=30) != 0:
                raise RuntimeError("o caixa novo não encerrou a primeira conexão normalmente")
            papel = "SELECT gerente FROM usuario WHERE id = ? AND ativo = 1"
            assert banco(novo, papel, pessoa) == 1, "o caixa novo não recebeu a gerente"

            def reconectar():
                assert banco(loja, papel, pessoa) == 0 and banco(novo, papel, pessoa) == 1
                _aux_nucleo.executar("lojas_de_teste", "reconectar_caixa_p4",
                                     {"RUSTINHO_LOJA_TESTE": novo}, raiz=base.RAIZ, offline=True)
                assert banco(novo, papel, pessoa) == 0, "o cargo não foi atualizado na reconexão"

            comissao.retirada_na_tela(loja, fotos, logs, pessoa, reconectar)
            comissao.comissao_apos_retirada(novo, fotos, logs)
            conferir("P8", "o caixa pendente confirmou e a senha de caixa não autoriza outra comissão", True)
        except Exception as e:
            conferir("P8", "retirada com um caixa desligado e confirmação na volta", False, repr(e))

        # P4: retirar o caixa novo (a lista de caixas é lida ao abrir a seção).
        rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "caixas"}, fotos, "p4_retirar")
        logs.append(rr.saida)
        rr.entrar("Ana")
        if not abrir_assunto_caixas(rr, "Versão dos caixas"):
            conferir("P4", "abrir Versão dos caixas", False)
            return
        t = esperar(rr, lambda x: tem_texto(x, NOME_NOVO) and tem_texto(x, "Retirar da loja"), 30)
        trazer_a_vista(rr, "Retirar da loja")
        if not rr.clicar("Retirar da loja"):
            conferir("P4", "a retirada pede a senha do gerente e não permite readmissão", False,
                     "não medido: sem o botão Retirar da loja")
            return
        t = esperar(rr, lambda x: tem_texto(x, "por que sai da loja"), 10)
        motivo_aberto = tem_texto(t, "por que sai da loja")
        motivo = "saiu da loja (teste do protocolo 4)"
        if motivo_aberto:
            digitar(motivo)
            clicar_ultimo(rr, "Retirar da loja")
        t = esperar(rr, lambda x: tem_texto(x, "Senha do gerente"), 15)
        pediu_senha_retirada = motivo_aberto and tem_texto(t, "Senha do gerente")
        senha_retirada_enviada = False
        if pediu_senha_retirada and clicar_abaixo(rr, "Senha do gerente"):
            digitar("12345678")
            senha_retirada_enviada = rr.clicar("Confirmar")
        rr.foto("-1-senha-retirada")
        if not senha_retirada_enviada:
            conferir("P4", "a retirada pede a senha do gerente", False,
                     f"pergunta do motivo {motivo_aberto}; pedido exibido {pediu_senha_retirada}; senha enviada {senha_retirada_enviada}")
            return
        # T022 (P7): o texto não diz mais "pela chave"; o caixa foi retirado "por um gerente", e o motivo vazio
        # (" Motivo: .") não aparece mais na Beta.
        t = esperar(rr, lambda x: tem_texto(x, "Foi retirado por um gerente"), 30)
        rr.foto("-2-retirado")
        retirado = tem_texto(t, "Foi retirado por um gerente") and tem_texto(t, "aprovação nova")
        motivo_vazio = tem_texto(t, "Motivo: .")
        conferir("P4b", "o caixa retirado não mostra motivo vazio nem \"pela chave\"",
                 not motivo_vazio and not tem_texto(t, "pela chave"),
                 f"motivo vazio {motivo_vazio}; pela chave {tem_texto(t, 'pela chave')}")
        sem_readmitir = not any(base.simples(tx) == "readmitir" for tx in textos_limpos(t))
        assinada = banco(loja, "SELECT COUNT(*) FROM caixa_retirada")
        com_motivo = banco(loja, "SELECT COUNT(*) FROM caixa_retirada WHERE json_extract(json,'$.motivo')=?", motivo)
        chaves_retiradas = banco(loja, "SELECT COUNT(*) FROM caixa_retirada_chave")
        conferir("P4", "a retirada pede a senha e não permite readmissão",
                 pediu_senha_retirada and senha_retirada_enviada and retirado and sem_readmitir
                 and assinada == 1 and com_motivo == 1 and chaves_retiradas == 1,
                 f"pedido {pediu_senha_retirada}; senha enviada {senha_retirada_enviada}; retirado por um gerente {retirado}; sem Readmitir {sem_readmitir}; "
                 f"retiradas assinadas {assinada}; com motivo {com_motivo}; chaves retiradas {chaves_retiradas}")
        antigos = ("Senha da rede da loja", "Liberar o lugar", "Readmitir",
                   "Liberar os caixas antigos", "Recusar os caixas antigos agora", "Por quantos dias")
        ausentes = [texto for texto in antigos if not tem_texto(t, texto)]
        conferir("P5", "a tela não mostra controles removidos da Beta", len(ausentes) == len(antigos),
                 f"controles ausentes {ausentes}; todos os controles verificados {antigos}")
        rr.fechar()

        # P6: M-28 (010, T013) na tela da senha: o mínimo de gerente é 4, com a recomendação de uma senha maior.
        # Parecer 40, M-2: a dica do campo é curta (cabe); a recomendação vem numa nota abaixo dos campos.
        dica_gerente = "Pelo menos 4 caracteres"
        nota_gerente = "Recomendamos uma senha maior, como uma frase curta"
        rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "loja"}, fotos, "p6_m28")
        logs.append(rr.saida)
        rr.entrar("Ana")
        t = esperar(rr, lambda x: tem_texto(x, nota_gerente), 20)
        dica = tem_texto(t, dica_gerente) and any(nota_gerente in tx for tx in textos_limpos(t))
        trazer_a_vista(rr, "Trocar minha senha")
        rr.foto("-0-campo-vazio")
        def preencher_senha(rotulo, valor):
            if not clicar_abaixo(rr, rotulo):
                raise RuntimeError(f"P6: o campo {rotulo} não ficou visível")
            time.sleep(0.3)
            base.xdo("key", "ctrl+a")
            digitar(valor)

        preencher_senha("Senha atual", base.SENHA["Ana"])
        preencher_senha("Nova senha", "123")
        preencher_senha("Repita a nova senha", "123")
        rr.clicar("Trocar minha senha")

        # A mensagem de recusa (a nota também traz "Recomendamos", então a conferência pede as duas partes).
        def mensagem_de_recusa(x):
            return any("pelo menos 4 caracteres" in tx and "Recomendamos uma senha maior" in tx
                       for tx in textos_limpos(x))
        t = esperar(rr, mensagem_de_recusa, 15)
        rr.foto("-1-recusada")
        recusada = mensagem_de_recusa(t)
        # Parecer 40, M-1: com exatamente 4 caracteres, a troca da própria senha dá certo.
        for rotulo in ("Nova senha", "Repita a nova senha"):
            preencher_senha(rotulo, "1234")
        # T021 (parecer 42, B-2): o botão pode ter saído da parte visível com a mensagem de recusa.
        trazer_a_vista(rr, "Trocar minha senha")
        rr.clicar("Trocar minha senha")
        t = esperar(rr, lambda x: tem_texto(x, "Senha trocada."), 15)
        rr.foto("-2-aceita-com-4")
        aceita = tem_texto(t, "Senha trocada.")
        # T021 (parecer 42, B-1): a prova de que a senha nova tem exatamente 4 caracteres é entrar com "1234" (se o
        # ctrl+a não tivesse limpado o campo, a senha seria outra e a entrada falharia).
        rr.fechar()
        rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "loja"}, fotos, "p6_m28_entra_com_4")
        logs.append(rr.saida)
        base.SENHA["Ana"] = "1234"   # o `entrar` dos roteiros usa a senha da tabela (é o fim do roteiro)
        rr.entrar("Ana")
        t = esperar(rr, lambda x: tem_texto(x, "Trocar minha senha"), 20)
        rr.foto("-3-entrou-com-4")
        entrou = tem_texto(t, "Trocar minha senha")
        conferir("P6", "M-28: a senha nova do gerente com 3 caracteres é recusada, com a recomendação, e com 4 vale",
                 dica and recusada and aceita and entrou,
                 f"dica e nota {dica}; recusada {recusada}; aceita com 4 {aceita}; entrou {entrou}")
    finally:
        escrever(troca, "fim.txt", "fim")
        if rr is not None:
            rr.fechar()
        parar(caixa)
        saida.close()
        for p in (troca, loja, novo):
            shutil.rmtree(p, ignore_errors=True)


def main():
    for p in ("Xvfb", "xdotool", "import", "cargo"):
        if not shutil.which(p):
            sys.exit(f"Falta o programa {p}")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-p4-")
    os.makedirs(fotos, exist_ok=True)
    base.exigir_isolamento(TELA)  # T023 (parecer 115, B-1)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1920x1080x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    resultados, logs = {}, []

    def conferir(codigo, nome, certo, detalhe=""):
        resultados[codigo] = (bool(certo), nome, detalhe)

    try:
        if xvfb.poll() is not None:
            sys.exit(f"Xvfb não abriu na tela {TELA}")
        for parte in (caixa_novo_na_tela, loja_na_tela):
            try:
                parte(fotos, logs, conferir)
            except Exception as e:  # noqa: BLE001  (o roteiro segue para a outra parte e conta a falha)
                conferir(f"P0-{parte.__name__}", f"{parte.__name__} chegou ao fim", False, repr(e))
        erros = [e for caminho in logs for e in tema.erros_de_script(caminho)]
        conferir("P7", f"zero TypeError/ReferenceError em {len(logs)} registros", not erros, "; ".join(erros[:5]))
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
    esperados = {"P1", "P2", "P2b", "P3", "P4", "P4b", "P5", "P6", "P7", "P8"}
    sys.exit(1 if reprovado or set(resultados) != esperados else 0)


if __name__ == "__main__":
    main()
