#!/usr/bin/env python3
"""016 T052 · T-47 (R4.6, R4.7; D44, Decisão 4b) e 023: o cartão do modo seguro e as frases do trabalho parado.

Com o abismo, o modo seguro é uma pílula (qml_023_faixas.py). O cartão do alto é a reserva, e aqui roda com --sem-abismo:
  - usa o fundo de destaque do tema, sem contorno nem degradê
  - é anunciado como alerta (ACESSIVEL:<faixa>:<papel AlertMessage>|<título>: …);
  - continua à vista depois de um toque no corpo (não minimiza, não some);
  - tem o botão no Tab (TESTE_FOCO chega no nome dele), o título "Atenção", e não sai em nenhuma tela.
O trabalho parado de Peças e de Compras (pendências de XML, arquivos esperando, notas de outro CNPJ, conferência) é uma frase
da tela com o botão ao lado: um toque nela não a tira, e o botão entra no Tab.

Sai com 0 (tudo certo), 1 (algo errado) ou 2 (inconclusivo: não conta como verde).

    RUSTINHO_TELA=:87 python3 app/testes/telas_faixas_cartao_016.py [pasta para as fotos]
"""

import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09 as base  # noqa: E402
from telas_d09 import PROGRAMA, RAIZ, TELA, Rustinho, montar_loja, xdo  # noqa: E402
import telas_modo_seguro as seguro  # noqa: E402
import _aux_nucleo  # noqa: E402
import tela_virtual  # noqa: E402

from telas_tema_0918 import cores_do_tema


def confere_cor(cor, textos):
    modo = linha(textos, "TESTE_FUNDO:")
    if not modo or not cor:
        return False
    c, _, largura, gradiente = cor.lower().split("|")
    return (c == cores_do_tema(modo.split("|")[-1])["cartaoDestaque"].lower()
            and float(largura) == 0 and not gradiente)


certos = 0
errados = 0
inconclusivo = False


def ok(nome, cond, detalhe="", foto=""):
    global certos, errados
    if cond:
        certos += 1
        print("✔ " + nome)
    else:
        errados += 1
        print("✘ " + nome + (f": {detalhe}" if detalhe else "") + (f" (foto: {foto})" if foto else ""))
    return cond


def linha(textos, prefixo):
    for _, _, t in textos:
        if t.startswith(prefixo):
            return t[len(prefixo):]
    return None


def papel_alerta(textos):
    v = linha(textos, "TESTE_PAPEL_ALERTA:")
    return v.strip() if v else None


def conferir_cartao(r, nome, faixa, titulo, botao, sufixo):
    """As cores, o papel acessível, o toque que não esconde e o botão no Tab."""
    t = r.textos()
    foto = r.foto(f"-{sufixo}")
    cor = linha(t, f"COR:{faixa}:")
    geo = linha(t, f"GEO:{faixa}:")
    ok(f"{nome}: a faixa tem as cores do cartão", confere_cor(cor, t), f"COR {cor}", foto)
    ac = linha(t, f"ACESSIVEL:{faixa}:")
    alerta = papel_alerta(t)
    ok(f"{nome}: o leitor de tela anuncia a faixa como alerta, com o título",
       ac is not None and alerta is not None and ac.split("|")[0] == alerta
       and ac.split("|", 1)[1].startswith(titulo), f"ACESSIVEL {ac}, alerta {alerta}", foto)
    # Um toque no título: a faixa continua (não minimiza nem some).
    alvo = [(x, y) for x, y, tx in t if tx == titulo]
    if alvo:
        xdo("mousemove", str(alvo[-1][0]), str(alvo[-1][1]), "click", "1")
        time.sleep(1.2)
        t2 = r.textos()
        # Revisão 26 (5a): também o lugar e o tamanho (GEO), para pegar a faixa que minimiza sem sumir.
        ok(f"{nome}: depois do toque, a faixa continua inteira", linha(t2, f"COR:{faixa}:") == cor
           and geo is not None and linha(t2, f"GEO:{faixa}:") == geo
           and any(tx == titulo for _, _, tx in t2),
           f"COR depois {linha(t2, f'COR:{faixa}:')}, GEO antes {geo}, depois {linha(t2, f'GEO:{faixa}:')}",
           r.foto(f"-{sufixo}-toque"))
    else:
        ok(f"{nome}: o título \"{titulo}\" está na tela", False, "título não achado", foto)
    if botao:
        achou = False
        for _ in range(40):
            xdo("key", "Tab")
            time.sleep(0.15)
            if linha(r.textos(), "TESTE_FOCO:") == botao:
                achou = True
                break
        ok(f"{nome}: o botão da faixa entra no Tab", achou, f"o foco não chegou em {botao}", r.foto(f"-{sufixo}-tab"))


def conferir_frase(r, nome, frase, botao, sufixo):
    """A frase da tela, o toque que não a tira e o botão no Tab."""
    def achada():
        return next(((x, y) for x, y, tx in r.textos() if frase in tx), None)
    onde = achada()
    if not ok(f"{nome}: a frase \"{frase}\" está na tela", onde is not None, "", r.foto(f"-{sufixo}")):
        return
    xdo("mousemove", str(onde[0]), str(onde[1]), "click", "1")
    time.sleep(1.2)
    ok(f"{nome}: depois do toque, a frase continua no lugar", achada() == onde, f"antes {onde}", r.foto(f"-{sufixo}-toque"))
    achou = False
    for _ in range(40):
        xdo("key", "Tab")
        time.sleep(0.15)
        if linha(r.textos(), "TESTE_FOCO:") == botao:
            achou = True
            break
    ok(f"{nome}: o botão da frase entra no Tab", achou, f"o foco não chegou em {botao}", r.foto(f"-{sufixo}-tab"))


def sem_abismo(caso):
    """O caso com o abismo desligado: é a reserva que aparece."""
    def rodar(fotos):
        antes = os.environ.get("RUSTINHO_ARGS_TESTE", "")
        os.environ["RUSTINHO_ARGS_TESTE"] = (antes + " --sem-abismo").strip()
        try:
            caso(fotos)
        finally:
            os.environ["RUSTINHO_ARGS_TESTE"] = antes
    rodar.__name__ = caso.__name__
    return rodar


@sem_abismo
def modo_seguro(fotos):
    pasta = tempfile.mkdtemp(prefix="rustinho-faixas-seguro-")
    try:
        montar_loja(pasta)
        seguro.estragar_lista_livre(os.path.join(pasta, "rustinho.db"))
        r = Rustinho(pasta, "TelaVender", {}, fotos, "faixa-modo-seguro")
        try:
            r.entrar("Ana")
            time.sleep(2)
            # A frase do modo seguro é a que a faixa diz ao leitor de tela: o roteiro a compara, sem repetir as palavras dela.
            dita = (linha(r.textos(), "ACESSIVEL:faixaModoSeguro:") or "").split(": ", 1)[-1]
            conferir_cartao(r, "modo seguro", "faixaModoSeguro", "Atenção", "botaoRestaurarBackupModoSeguro", "1")
            # Revisão 26 (achado 2): com o foco no botão da faixa (o Tab acima), o Esc ainda volta a tela.
            pilha0 = linha(r.textos(), "TESTE_PILHA:")
            xdo("key", "Escape")
            time.sleep(1.5)
            t = r.textos()
            pilha1 = linha(t, "TESTE_PILHA:")
            ok("modo seguro: com o foco no botão da faixa, o Esc volta a tela (Vender → Início)",
               pilha0 is not None and pilha1 is not None and int(pilha1) == int(pilha0) - 1,
               f"pilha antes {pilha0}, depois {pilha1}", r.foto("-2"))
            # Em outra tela, a faixa continua.
            ok("modo seguro: a faixa continua no Início", linha(t, "COR:faixaModoSeguro:") is not None
               and dita != "" and any(tx == dita for _, _, tx in t), f"a frase: {dita}", r.foto("-2"))
            # Revisão 26 (achado 3): o clique no "Restaurar um backup" abre o backup e não leva o teclado para o
            # botão (a faixa fica fora da pilha: com o foco nele, o Enter repetiria a ida e a tela nova ficaria sem
            # teclado).
            b = [(x, y) for x, y, tx in t if tx == "Restaurar um backup"]
            if not ok("modo seguro: o botão \"Restaurar um backup\" está na faixa", bool(b), "", r.foto("-3")):
                return
            xdo("mousemove", str(b[-1][0]), str(b[-1][1]), "click", "1")
            time.sleep(2)
            t = r.textos()
            pilha2 = linha(t, "TESTE_PILHA:")
            foco = linha(t, "TESTE_FOCO:")
            ok("modo seguro: o clique no botão abriu o backup (a pilha cresceu)",
               pilha1 is not None and pilha2 is not None and int(pilha2) == int(pilha1) + 1,
               f"pilha antes {pilha1}, depois {pilha2}", r.foto("-4"))
            ok("modo seguro: depois do clique, o teclado não ficou no botão da faixa",
               foco != "botaoRestaurarBackupModoSeguro", f"TESTE_FOCO {foco}", r.foto("-4"))
            # O mesmo pelo Tab e Enter: a tela nova recebe o teclado.
            xdo("key", "Escape")
            time.sleep(1.5)
            # Revisão 27 (4): o Esc volta da tela do backup para a de antes do clique.
            pilha3 = linha(r.textos(), "TESTE_PILHA:")
            ok("modo seguro: o Esc depois do clique volta para a tela de antes",
               pilha3 is not None and pilha3 == pilha1,
               f"pilha antes do clique {pilha1}, depois do Esc {pilha3}", r.foto("-4b"))
            achou = False
            for _ in range(40):
                xdo("key", "Tab")
                time.sleep(0.15)
                if linha(r.textos(), "TESTE_FOCO:") == "botaoRestaurarBackupModoSeguro":
                    achou = True
                    break
            if ok("modo seguro: o botão volta a entrar no Tab", achou, "", r.foto("-5")):
                xdo("key", "Return")
                time.sleep(2)
                t = r.textos()
                foco = linha(t, "TESTE_FOCO:")
                ok("modo seguro: depois do Enter no botão, o teclado não ficou no botão da faixa",
                   foco != "botaoRestaurarBackupModoSeguro"
                   and int(linha(t, "TESTE_PILHA:") or 0) == int(pilha1 or 0) + 1,
                   f"TESTE_FOCO {foco}, pilha {linha(t, 'TESTE_PILHA:')}", r.foto("-6"))
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def dentro(geo, largura, altura):
    """GEO "x,y,w,h" inteira dentro de largura × altura."""
    try:
        x, y, w, h = (float(v) for v in geo.split(","))
    except (AttributeError, ValueError):
        return False
    return w > 0 and h > 0 and x >= 0 and y >= 0 and x + w <= largura + 0.5 and y + h <= altura + 0.5


@sem_abismo
def modo_seguro_temas(fotos):
    """Revisão 26 (achado 4): a faixa do modo seguro nos temas escuro e roxo (as cores do cartão são as mesmas) e
    na janela pequena de 340 × 480 (a faixa e o botão inteiros, dentro da largura)."""
    for tema in ("dely_noite", "cerejeira"):
        pasta = tempfile.mkdtemp(prefix=f"rustinho-faixas-{tema}-")
        try:
            montar_loja(pasta)
            # O tema antes de estragar o banco: com o defeito, o núcleo não abre o banco para gravar.
            _aux_nucleo.executar("estavel", "executar_por_fora", {
                "RUSTINHO_LOJA_TESTE": pasta,
                "RUSTINHO_SQL": "DELETE FROM config WHERE chave IN ('tela_tema', 'tela_escura');"
                                f"INSERT INTO config (chave, valor) VALUES ('tela_tema', '{tema}');"}, raiz=RAIZ)
            seguro.estragar_lista_livre(os.path.join(pasta, "rustinho.db"))
            r = Rustinho(pasta, "TelaVender", {}, fotos, f"faixa-modo-seguro-{tema}")
            try:
                r.entrar("Ana")
                time.sleep(2)
                t = r.textos()
                foto = r.foto("-1")
                # Revisão 27 (2): o tema foi aplicado de fato (sem isso, o teste passaria no tema claro).
                fundo = linha(t, "TESTE_FUNDO:")
                ok(f"modo seguro, tema {tema}: o tema foi aplicado", fundo is not None and fundo.endswith("|" + tema),
                   f"TESTE_FUNDO {fundo}", foto)
                cor = linha(t, "COR:faixaModoSeguro:")
                ok(f"modo seguro, tema {tema}: a faixa tem as cores do cartão", confere_cor(cor, t), f"COR {cor}", foto)
                if tema != "cerejeira":
                    continue
                ids = subprocess.run(["xdotool", "search", "--onlyvisible", "--class", "rustinho"],
                                     env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True).stdout.split()
                if not ids:
                    raise RuntimeError("a janela do Rustinho não foi achada para mudar o tamanho")
                for i in ids:
                    xdo("windowmove", i, "0", "0")
                    xdo("windowsize", i, "340", "480")
                time.sleep(2)
                t = r.textos()
                foto = r.foto("-340x480")
                geo = linha(t, "GEO:faixaModoSeguro:")
                ok("modo seguro em 340 × 480: a faixa inteira dentro da janela", dentro(geo, 340, 480),
                   f"GEO {geo}", foto)
                b = [(x, y) for x, y, tx in t if tx == "Restaurar um backup"]
                ok("modo seguro em 340 × 480: o botão \"Restaurar um backup\" à vista, dentro da largura",
                   bool(b) and 0 <= b[-1][0] <= 340, f"botão {b}", foto)
            finally:
                r.fechar()
        finally:
            shutil.rmtree(pasta, ignore_errors=True)


def pendencias_xml(fotos):
    pasta = tempfile.mkdtemp(prefix="rustinho-faixas-pecas-")
    try:
        _aux_nucleo.executar("lojas_de_teste", "montar_pendencias_com_caixa", {"RUSTINHO_LOJA_TESTE": pasta}, raiz=RAIZ)
        r = Rustinho(pasta, "TelaPecas", {}, fotos, "faixa-pecas")
        try:
            r.entrar("Ana")
            time.sleep(3)
            # A frase passou para a dica do botão. Abrir a lista e voltar não dispensa a pendência.
            t = r.textos_para_clicar()
            onde = linha(t, "GEO:botaoPendenciasXml:")
            titulo = "2 pendências XML"
            if not ok("Peças: a contagem aparece no botão do assistente",
                      onde and any(s == titulo for _, _, s in t), "", r.foto("-1")):
                return
            x, y, w, h = map(int, onde.split(","))
            xdo("mousemove", str(x + w // 2), str(y + h // 2))
            time.sleep(1)
            ok("Peças: a dica explica o que falta",
               any("2 itens de XML esperam virar peça." in s for _, _, s in r.textos()), "", r.foto("-1-dica"))
            xdo("click", "1")
            aberto = r.esperar_vao(lambda tx: any(s == "Pendências de identificação" for _, _, s in tx))
            ok("Peças: o toque abre as pendências",
               any(s == "Pendências de identificação" for _, _, s in aberto), "", r.foto("-1-abriu"))
            xdo("key", "Escape")
            voltou = r.esperar_vao(lambda tx: any(s == titulo for _, _, s in tx))
            ok("Peças: depois de voltar, a contagem continua no lugar",
               linha(voltou, "GEO:botaoPendenciasXml:") == onde and any(s == titulo for _, _, s in voltou),
               "", r.foto("-1-volta"))
            for _ in range(40):
                xdo("key", "Tab")
                time.sleep(0.15)
                if linha(r.textos(), "TESTE_FOCO:") == "botaoPendenciasXml":
                    break
            ok("Peças: o botão das pendências entra no Tab", linha(r.textos(), "TESTE_FOCO:") == "botaoPendenciasXml",
               "", r.foto("-1-tab"))
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def arquivo_esperando(pasta):
    """Um arquivo à espera em Compras, guardado como o núcleo guarda (024 T006): a tela lê a espera do banco ao abrir."""
    caminho = os.path.join(pasta, "nota-esperando.xml")
    with open(caminho, "w", encoding="utf-8") as f:
        f.write("<nfeProc/>")
    estado = json.dumps({"arquivos": [caminho]})
    resumo = hashlib.sha256(estado.encode()).hexdigest()
    texto = estado.replace("'", "''")
    sql = f"""INSERT INTO trabalho
        (id, usuario_id, dispositivo_origem, tipo, alvo_id, titulo, estado_json, resumo_sha256,
         criado_em, atualizado_em, atualizado_ms, guardado_aqui_ms, anotado)
        VALUES ('espera-teste', (SELECT id FROM usuario WHERE nome = 'Ana'),
        (SELECT valor FROM config WHERE chave = 'dispositivo_id'), 'importacao', 'compras', 'Espera de teste', '{texto}',
        '{resumo}', datetime('now'), datetime('now'), unixepoch() * 1000, unixepoch() * 1000, 1)"""
    _aux_nucleo.executar("estavel", "executar_por_fora", {"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_SQL": sql}, raiz=RAIZ)


def compras(fotos):
    pasta = tempfile.mkdtemp(prefix="rustinho-faixas-compras-")
    try:
        # Duas notas de outro CNPJ, com os arquivos (as mesmas da T054): a espera está no banco, e a tela a lê ao abrir.
        loja_das_notas = os.path.join(pasta, "outro-cnpj")
        _aux_nucleo.executar("lojas_de_teste", "montar_geometria",
                             {"RUSTINHO_LOJA_TESTE": loja_das_notas, "RUSTINHO_NOTAS_T054": "2"}, raiz=RAIZ)
        r = Rustinho(loja_das_notas, "TelaCompras", {}, fotos, "faixa-compras-cnpj")
        try:
            r.entrar("Ana")
            time.sleep(2.5)
            conferir_frase(r, "Compras, outro CNPJ", "2 notas são de outro CNPJ.", "botaoVerNotasDeOutroCnpj", "1")
            # O botão abre a lista no vão, e o clique numa nota mostra os dois CNPJs no mesmo vão (a lista espera).
            for alvo, abre in (("Ver as notas", "Notas de outro CNPJ"), ("nota 501", "CNPJ da nota é diferente")):
                onde = [(x, y) for x, y, tx in r.textos_para_clicar() if alvo in tx]
                if not ok(f"Compras, outro CNPJ: \"{alvo}\" está à vista", bool(onde), "", r.foto("-sem-alvo")):
                    return
                xdo("mousemove", str(onde[0][0]), str(onde[0][1]), "click", "1")
                time.sleep(1.5)
                t = r.textos()
                fora = base.janelinha_no_vao(t)
                ok(f"Compras, outro CNPJ: \"{alvo}\" abre \"{abre}\" no vão",
                   not fora and any(abre in tx for _, _, tx in t), fora, r.foto("-conflito"))
            ok("ConflitoCnpj: diz que a nota não entrou",
               any("não é a loja. A nota não foi importada" in tx for _, _, tx in r.textos()), "", r.foto("-conflito"))
        finally:
            r.fechar()
        montar_loja(os.path.join(pasta, "loja"))
        arquivo_esperando(os.path.join(pasta, "loja"))
        r = Rustinho(os.path.join(pasta, "loja"), "TelaCompras", {}, fotos, "faixa-compras-espera")
        try:
            r.entrar("Ana")
            time.sleep(2.5)
            conferir_frase(r, "Compras, esperando", "1 arquivo espera", "botaoImportarAgora", "1")
        finally:
            r.fechar()
        r = Rustinho(os.path.join(pasta, "loja"), "TelaCompras", {"filtro": "aguardando_autorizacao"}, fotos,
                     "faixa-compras-conferencia")
        try:
            r.entrar("Ana")
            time.sleep(2.5)
            conferir_frase(r, "Compras, conferência", "Todas as notas de compra já tiveram a autorização conferida.",
                           "botaoMostrarTodasConferencia", "1")
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def main():
    global inconclusivo
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            print(f"inconclusivo: falta o programa {p}")
            sys.exit(2)
    if not os.path.exists(PROGRAMA):
        print(f"inconclusivo: compile antes ({PROGRAMA})")
        sys.exit(2)
    base.exigir_isolamento(TELA)
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-faixas-")
    os.makedirs(fotos, exist_ok=True)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    try:
        for caso in (modo_seguro, modo_seguro_temas, pendencias_xml, compras):
            try:
                caso(fotos)
            except Exception as e:  # noqa: BLE001 — uma quebra do roteiro não é reprovação: fica inconclusivo
                print(f"inconclusivo em {caso.__name__}: {type(e).__name__}: {e}")
                inconclusivo = True
    finally:
        xvfb.terminate()
    print(f"RESULTADO: {certos} certos, {errados} errados" + (" (com inconclusivo)" if inconclusivo else ""))
    print("fotos em", fotos)
    sys.exit(1 if errados else 2 if inconclusivo else 0)


if __name__ == "__main__":
    main()
