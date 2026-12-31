#!/usr/bin/env python3
import os, re, sys, tempfile, time, subprocess as sp
from pathlib import Path
from PIL import Image
sys.path.insert(0, str(Path(__file__).resolve().parent))
import tela_virtual
import telas_pendencias_xml_016 as p
import telas_tema_0918 as tema
import telas_titulo_seta as topo
import telas_d09 as d
from telas_pendencias_xml_016 import geo, linha, tecla, esperar, sql_pendencia as item

fotos = sys.argv[1]
placar = p.Placar()
caso = os.getenv("XML1", "")
P = p.TELA_ASSISTENTE
# As duas listas também entram no Tab, uma vez cada; dentro delas quem anda são as setas (T156).
ordem = "botaoVerCertezas botaoDesfazerCertezas botaoRevisarNovas botaoComecarEscolhas botaoVerFeito botaoDiferencas".split()
nota = "Aqui há mais de um caminho. O Rustinho não decide por você. Mostra as opções lado a lado e diz o que acontece em cada uma."

def exigir(ok, msg):
    if not ok:
        raise RuntimeError(msg)

class Falhou(Exception):
    pass

def prova(ok, msg, dados=""):
    if not ok:
        raise Falhou(f"{msg} {dados}")

def base(raiz, nome, modo):
    pasta = p.loja(raiz, nome + modo + str(time.monotonic_ns()))
    tema.gravar_tema(pasta, *tema.TEMA_NO_BANCO[modo])
    a, b = p.produtos(pasta, 2)
    sql = ""
    if nome in "AB":
        sql += p.sql_certeza(pasta, "cc", "CERT-X12", a)
    if nome != "C":
        sql += item("fr", "Z1", "PECA CURTA", "codigo_fraco_sem_gtin")
    if nome == "A":
        doc = "04252011000110"
        sql += p.sql_fornecedor("f3", doc, "FREIOS SERRA")
        sql += item("gt", "GT-120", "ROLAMENTO RODA TRASEIRA 32206", doc=doc, nome="FREIOS SERRA",
                    gtins='[{"codigo":"7891234567895","tipo":"comercial","origem":"cEAN"}]')
        sql += item("si", "***", "PECA SEM CODIGO", "codigo_so_de_simbolos")
        sql += item("re", "REP-201", "PECA REPETIDA", "codigo_repetido")
        sql += item("ou", "OUT-343", "OUTRA PECA", "codigo_de_outra_peca")
        sql += "".join(item("n"+str(i), f"NN-{i}99", f"PECA NOVA XML {i}", doc=p.DOC_OUTRO,
                            nome=p.NOME_OUTRO) for i in range(3))
    if nome in "AC":
        f = f"(SELECT id FROM pessoa WHERE documento = '{p.DOC_FORN}')"
        sql += (f"INSERT INTO produto_fornecedor (fornecedor_id,codigo_compacto,codigo,produto_id,fator,atualizado_em)"
                f" VALUES ({f},'dd01','DD-01','{a}',1000,'{p.AGORA}');"
                f"INSERT INTO sync_conflito (tabela,chave,ficou,perdeu,dispositivo,quando,dados_perdeu)"
                f" VALUES ('produto_fornecedor',json_array({f},'dd01'),'a','b','outro-caixa','{p.AGORA}',"
                f" json_object('produto_id','{b}','fator',1000));" + item("dp","DD-01","PECA EM DISPUTA"))
    p.por_fora(pasta, sql)
    return pasta

def ler(t, k):
    x,y,w,h = geo(t,k)
    v = {s for a,b,s in t if abs(a-x-w/2)<=1 and abs(b-y-h/2)<=1 and not re.match(r"^[A-Z_]+:",s)}
    exigir(len(v)==1, (k,v))
    return v.pop()

def abrir(pasta, tela, marca,props=None):
    r = p.abrir(placar, pasta, tela, props or {}, fotos, marca, "--medir-toque")
    r.entrar("Ana")
    exigir(esperar(lambda: p.pilha(r.textos()) >= 2,20), tela)
    if tela == P:
        exigir(p.pronto(r) and p.modelo(r.textos())["pagina"]=="triagem", marca)
    p.redimensionar(r,1280,760)
    return r

def pergunta_no_vao(t, onde):
    """A pergunta aberta no vão (0.9.20), com a seta no canto e o título inteiro na altura dela. Devolve os dois."""
    erro = d.janelinha_no_vao(t)
    exigir(not erro, f"{onde}: {erro}")
    seta = d.setas_da_tela(t)[1]
    cartao, tit = d.geos_de(t, "fundoDaJanelinha")[0], topo.par_seta_titulo(t, True)[1]
    exigir(tit and not tit[6] and cartao[0] <= tit[0] and tit[0] + tit[2] <= cartao[0] + cartao[2], f"{onde}: título {tit}")
    exigir(tit[0] > seta[0] + seta[2] and abs(tit[4] - seta[1] - seta[3]/2) <= 4, f"{onde}: seta {seta}, título {tit}")
    return seta, tit

def comum(raiz):
    pasta = p.loja(raiz,"controle")
    dados = []
    for tela in ["TelaVender","TelaPeca"]:
        r = abrir(pasta,tela,tela)
        try:
            if tela == "TelaPeca":
                tecla("Tab")
                p.digitar("Teste")
                r.clicar_seta_de_cima()
                exigir(esperar(lambda: r.tem("Descartar") and not d.janelinha_no_vao(r.textos())), "Painel")
                time.sleep(1)
            t = r.textos()
            seta,tit = pergunta_no_vao(t,tela) if tela=="TelaPeca" else topo.par_seta_titulo(t)
            exigir(seta and tit and geo(t,"acoesDoTopo"), tela)
            dados += [s for _,_,s in t if s.startswith(("GEO:setaDeRetorno:","GEO:tituloDoTopo:","GEO:acoesDoTopo:","GEO:fundoDaJanelinha:","TITULO:"))]
            if tela=="TelaPeca":
                # A menor janela do computador; a de celular saiu do escopo (dono, 30/12).
                p.redimensionar(r,800,600)
                t=r.textos()
                a,h=pergunta_no_vao(t,"Painel na janela pequena")
                exigir(0<=a[0] and a[0]+a[2]<=801 and 0<=h[0] and h[0]+h[2]<=801,"Painel na janela pequena")
                dados.append([a,h[:7]])
        finally:
            r.fechar()
    print("GEO9",repr(dados),flush=True)
    ref = os.getenv("XML1_REF")
    if ref:
        prova(repr(dados)==ref,"9 geometria",(ref,dados))

def razao(a,b):
    def luz(c):
        s=[v/255 for v in c]
        return .05+sum(w*(v/12.92 if v<=.04045 else ((v+.055)/1.055)**2.4) for v,w in zip(s,(.2126,.7152,.0722)))
    x,y=luz(a),luz(b)
    return max(x,y)/min(x,y)

def pixel(img,g,alvo,fundo,n,msg,minimo=3):
    x,y,w,h=g
    cores=list(img.crop((x,y,x+w,y+h)).getdata())
    prova(sum(tema.perto(c,alvo,6) and razao(c,fundo)>=minimo for c in cores)>=n,msg,(g,alvo,fundo))

def borda(img,t,k,c,foco):
    x,y,w,h=geo(t,k)
    fundo=img.getpixel((x+7,y+h//2))
    prova(tema.perto(fundo,c["secundario"],2),"8 botão claro")
    # 024 (T064): o anel do foco, na cor do foco, fica por fora do botão. T156: botão claro sem contorno nenhum.
    if foco:
        pixel(img,(x+w//3,y-2,w//3,1),c["foco"],fundo,w//5,"8 foco")
    linha_de_cima=[img.getpixel((a,y)) for a in range(x+w//3,x+2*w//3)]
    prova(not any(tema.perto(p_,c["contornoCampo"],6) for p_ in linha_de_cima),"8 contorno")
    pixel(img,(x+4,y+4,w-8,h-8),c["acao"],fundo,6,"8 texto botão",4.5)

def olho(img,t,modo,oculto):
    x,y,w,h=geo(t,"olho")
    fundo=img.getpixel((x+9,y+h//2))
    # 024 (T069): cada tema tem as cores do olho dele, as mesmas de dia e de noite.
    o=tema.cores_do_olho(modo)["fechado" if oculto else "aberto"]
    prova(tema.perto(fundo,o["meio"],12),"8 pílula")
    tinta=o["desenho"]
    pixel(img,(x+w//2-12,y+h//2-12,24,24),tinta,fundo,5,"8 olho")
    prova(any(abs(a-x-w/2)<=1 and abs(b-y-h/2)<=1 and z==("Mostrar valores" if oculto else "Esconder valores") for a,b,z in t),"1 olho")

def cabeca(t, longa=False):
    s,h = topo.par_seta_titulo(t)
    x,y,w,z = geo(t,"rotuloDaPagina")
    l,c,*_ = linha(t,"TEXTO:rotuloDaPagina:")[-1].split("|")
    prova(y+z<=h[1]+1 and x==h[0],"1 ordem",(y,z,h))
    prova(abs(s[1]+s[3]/2-h[4])<=2 and c=="0","1 quebra",(s,h,l,c))
    if longa:
        # celular fora do escopo: dono, 30/12/2026. No computador só quebra se a largura natural pedir.
        texto = ler(t,"rotuloDaPagina")
        prova(texto=="Pendências de identificação · escolha 1 de 4","1 escolha",texto)
        ret, = [r for r in linha(t,"RET:") if r.endswith("|Rotulo|"+texto)]
        largura,altura,desenho,alto,natural = map(float,ret.split("|")[0].split(",")[2:7])
        prova(desenho<=largura+1 and alto<=altura+1 and (int(l)>1 if natural>largura else int(l)==1),
              "1 quebra da escolha",(l,ret))
        return
    f = geo(t,"fraseTriagem")
    b = geo(t,"cabecalhoDaTela")
    prova(abs(s[0]-geo(t,"cartoes")[0])<=2,"1 seta")
    # A figura fica só no Início (01 §5).
    prova(not geo(t,"textoDoOlho") and not geo(t,"orbeDoTopo"),"1 topo")
    anteriores=[]
    for k in ("olho",):
        item=geo(t,k)
        prova(item and 0<=item[0] and sum(item[::2])<=geo(t,"telaPendenciasXml")[2]
              and sum(item[1::2])<=f[1] and not any(p.sobrepoe(item,j) for j in anteriores),"1 topo",k)
        anteriores.append(item)
    prova(abs(f[0]-geo(t,"cartoes")[0])<=2 and f[0]<h[0]-10 and f[1]>=b[1]+b[3],"1 frase",(f,h))

def cor(t,k):
    return linha(t,"COR:"+k+":")[-1].split("|")[0].upper()

def barra(t,ns,cores):
    x,y,w,h = geo(t,"barraXml")
    fim = x
    larguras = []
    n = sum(v>0 for v in ns)
    for i,(k,v,key) in enumerate(zip(["Feitas","Novas","Escolhas"],ns,["barraFeito","barraNovas","barraEscolhas"])):
        g = geo(t,"barra"+k)
        if not v:
            prova(not g,"2 zero")
            continue
        a,b,l,z = g
        prova(abs(a-fim)<=1,"2 intervalo",(a,fim))
        larguras.append((l,v))
        prova(cor(t,"barra"+k)==cores[key],"8 segmento")
        fim = a+l+4
    prova(abs(fim-4-x-w)<=1,"2 ponta")
    for l,v in larguras:
        prova(abs(l-(w-4*(n-1))*v/sum(ns))<=2,"2 largura",(l,w,v))
    prova(ler(t,"barraResolvidas")==f"{ns[0]} de {sum(ns)} resolvidas","2 conta")

def totais(t):
    return [int(ler(t,"totalFornecedor"+str(i))) for i in range(len(p.geos(t,"totalFornecedor")))]

def conferir(t,nome,modo,img,larg):
    g = lambda k: geo(t,k)
    cores = tema.cores_da_paleta(modo)
    ns = dict(A=(2,3,5),B=(1,0,1),C=(0,0,1),D=(0,0,1))[nome]
    numero = dict(A=3,B=4,C=5,D=7)[nome]
    exigir(g("telaPendenciasXml")[2]==larg and g("cartoes") and p.modelo(t)["pagina"]=="triagem","despejo")
    cabeca(t)
    prova(any("|Nota|" in s and s.endswith("|"+ler(t,"fraseTriagem")) for s in linha(t,"RET:")),"1 itálico")
    caixas = ["cartao"+s for s in ["Certezas","Novas","Escolhas"]]
    prova(all(g(k) for k in caixas),f"{numero} cartões")
    prova(int(ler(t,"numcartaoEscolhas"))==ns[2],f"{numero} terceiro")
    prova(g("porMotivo"),f"{numero} motivos")
    if not ns[1]:
        prova(not g("botaoRevisarNovas"),f"{numero} sem novas")
    if not ns[0]:
        prova(not g("botaoVerCertezas") and not g("botaoDesfazerCertezas"),f"{numero} sem certezas")
    if nome=="C":
        prova(not g("botaoComecarEscolhas"),"5 começar")
        lg,bd=g("linhaGerente"),g("botaoDiferencas")
        prova(lg and bd and lg[0]<=bd[0] and lg[1]<=bd[1] and sum(bd[::2])<=sum(lg[::2])+1 and sum(bd[1::2])<=sum(lg[1::2])+1
              and not g("motivo0"),"5 gerente")
        prova(ler(t,"textoGerente")=="1 item para conferir em Duplicatas.","5 frase")
        prova(ler(t,"botaoDiferencas")=="Abrir Diferenças entre caixas","5 destino")
    if nome=="A":
        for i in range(3):
            med,=linha(t,"TEXTO:nomeFornecedor"+str(i)+":")
            prova(med.split("|")[1]=="0","10 reticências")
        prova(ler(t,"notacartaoEscolhas")==nota,"3 nota")
        prova(p.tem_texto(t,"1 pelo código de barras · 1 pelo código do fornecedor"),"3 caminhos")
        valores = totais(t)
        prova(sum(valores)==10 and max(valores)>5,"6 soma",valores)
        prova(valores==[6,3,1],"6 ordem",valores)
        prova(ler(t,"nomeFornecedor2")=="FREIOS SERRA","6 nome")
        prova(ler(t,"tituloMotivo")=="As 5 escolhas, por motivo","3 título")
        prova(g("linhaGerente")[1]>g("motivo2")[1],"3 gerente")
        prova(p.tem_texto(t,"Código do fornecedor curto demais e sem código de barras"),"3 agrupamento")
    else:
        prova(ler(t,"tituloMotivo")==("Em Duplicatas" if nome=="C" else "1 escolha, por motivo"),f"{numero} singular")
        prova(ler(t,"tagcartaoEscolhas")==("Depois" if nome=="C" else "Seu próximo passo")
              and ler(t,"tagcartaoNovas")=="Peças novas",f"{numero} passo")
        prova(ler(t,"apoiocartaoEscolhas")=="Perto de 1 minuto" if nome!="C" else not g("apoiocartaoEscolhas"),f"{numero} tempo")
    mm = sorted(p.geos(t,"totalMotivo"))
    prova([int(ler(t,k)) for k in mm]==([2,1,1] if nome=="A" else [] if nome=="C" else [1]),f"{numero} linhas")
    for k in mm+["rotuloDaPagina"]:
        prova(cor(t,k)==cores["acao"],"8 tinta",k)
    for k in ["tituloMotivo"]+(["tituloFornecedor"] if nome=="A" else []):
        prova(cor(t,k) in (cores["tintaEscura"],cores["tintaClara"]),"8 tinta",k)
    barra(t,ns,cores)
    for k,v,tinta,chip in zip(caixas,ns,["certo","acao","atencao"],["chipFeito","chipNovas","chipEscolhas"]):
        prova(ler(t,"num"+k)==str(v),f"{numero} número",k)
        if not v:
            prova(ler(t,"nota"+k)=="Nada aqui por enquanto.",f"{numero} vazio",k)
        if larg>=1024 and v:
            x,y,w,h = g("num"+k)
            pixels = img.crop((x,y,x+w,y+h))
            prova(any(tema.perto(c,cores[tinta],3) for c in pixels.getdata()),f"{numero} pixel",k)
            x,y,w,h=g("chip"+k)
            fundo=img.getpixel((x+4,y+h//2))
            prova(tema.perto(fundo,cores[chip],2),"8 fundo")
            pixel(img,(x+6,y+6,w-12,h-12),cores[tinta],fundo,6,"8 ícone")
    if nome=="A":
        olho(img,t,modo,True)
        if larg==1920:
            for k in (ordem[0],ordem[3]):
                borda(img,t,k,cores,False)
            for i in range(3):
                x,y,w,h=g("motivo"+str(i))
                fundo=img.getpixel((x+5,y+h//2))
                prova(fundo==tema.rgb(cores["zebra" if i%2 else "cartao"]),"8 faixa")
                for prefixo in ("nomeMotivo","dicaMotivo","totalMotivo"):
                    key=prefixo+str(i)
                    pixel(img,g(key),cor(t,key),fundo,2,"8 motivo",4.5)
        f,m = g("porFornecedor"),g("porMotivo")
        for i,v in enumerate(valores):
            x,y,w,h = g("linhaFornecedor"+str(i))
            tr = g("trilho"+str(i))
            reg = g("regua"+str(i))
            prova(w>=.9*f[2] and abs(reg[2]-tr[2]*v/6)<=1,"6 régua")
            prova(cor(t,"regua"+str(i))==cores["barraNovas"] and cor(t,"trilho"+str(i))==cores["trilho"],"8 régua")
            if larg==1920:
                esperado = cores["zebra" if i%2 else "cartao"]
                prova(cores["zebra"]!=cores["cartao"] and img.getpixel((x+6,y+h//2))==tema.rgb(esperado),"6 zebra")
                prova(img.getpixel((reg[0]+reg[2]//2,reg[1]+4))==tema.rgb(cores["barraNovas"]),"8 pixel")
        prova(abs(f[2]/(m[2]+f[2])-.4)<=.05 and m[0]-sum(f[::2])==18 and f[1]==m[1],"7 colunas")
    if nome=="D":
        prova(not g("porFornecedor") and min(g(k)[2] for k in ["porMotivo","podeParar"])>=.9*g("cartoes")[2],"7 inteira")
    blocos = [g(k) for k in caixas+["porFornecedor","porMotivo","podeParar"] if g(k)]
    for i,a in enumerate(blocos):
        prova(0<=a[0]<=larg-a[2] and not any(p.sobrepoe(a,b) for b in blocos[:i]),"7 corte",a)
    ret = linha(t,"RET:")
    exigir(ret,"sem medidas")
    for s in ret:
        x,y,w,h,cw,ch,*_ = map(float,s.split("|")[0].split(","))
        if y>=g("cartoes")[1] and w>0:
            prova(x>=-1 and x+w<=larg+1 and ch<=h+2 and cw<=w+2,"7 texto",s)

def tab(r,alvos,voltar=False):
    for i in range(30):
        tecla("shift+Tab" if voltar else "Tab")
        t = r.textos()
        k = p.foco(t)
        if k in ordem:
            prova(k==alvos[0],"6 Tab",(k,alvos))
            a,b = geo(t,k),geo(t,"rolagemTriagem")
            prova(b[1]<=a[1] and a[1]+a[3]<=b[1]+b[3]+1,"7 foco",k)
            alvos = alvos[1:]
            if not alvos:
                return
    raise RuntimeError("Tab não alcançou "+str(alvos))

def voltar_ao_primeiro_botao(r,t):
    # Revisar e cadastrar já tem foco ao abrir e ao retomar a triagem.
    prova(p.foco(t)==ordem[2],"6 foco inicial",p.foco(t))
    tab(r,ordem[1::-1],voltar=True)

def testar(raiz,nome,modo):
    pasta = base(raiz,nome,modo)
    r = abrir(pasta,P,nome+modo)
    try:
        tamanhos = [(1280,760)]
        if nome=="A" and caso in ("","A"):
            tamanhos += [(1920,1080)]
            if not caso:
                tamanhos += [(1024,600)]
        for w,h in tamanhos:
            if w!=1280:
                p.redimensionar(r,w,h)
            t = r.textos()
            exigir(tema.janela_do_rustinho()==(0,0,w,h),(w,h))
            path = r.foto(f"-{w}")
            img = Image.open(path).convert("RGB").crop((0,0,w,h))
            img.save(path)
            conferir(t,nome,modo,img,w)
            if w==1920:
                voltar_ao_primeiro_botao(r,t)
                borda(Image.open(r.foto("-foco")).convert("RGB"),r.textos(),ordem[0],tema.cores_da_paleta(modo),True)
                tab(r,ordem[1:4])
                borda(Image.open(r.foto("-foco2")).convert("RGB"),r.textos(),ordem[3],tema.cores_da_paleta(modo),True)
                exigir(p.clicar_obj(r,"olho"),"olho")
                p.xdo("mousemove","1","1")
                time.sleep(.3)
                olho(Image.open(r.foto("-aberto")).convert("RGB"),r.textos(),modo,False)
                tecla("F12")
                time.sleep(.4)
                olho(Image.open(r.foto("-fechado")).convert("RGB"),r.textos(),modo,True)
        if caso not in ("","A") or modo!="dely":
            return
        if nome=="C":
            tab(r,["botaoDiferencas"])
            tecla("Return")
            prova(esperar(lambda: p.abriu_duplicatas(r.textos(), p.pilha(t))),"5 Enter")
        if nome=="A":
            tab(r,ordem[4:])
            if caso:
                p.redimensionar(r,800,600)
            tab(r,ordem[:4])
            tecla("Return")
            exigir(esperar(lambda: (p.modelo(r.textos()) or {}).get("pagina")=="escolhas"),"escolhas")
            r.foto("-escolha")
            cabeca(r.textos(),True)
            tecla("Escape")
            exigir(esperar(lambda: r.tem("Guardado às") and p.modelo(r.textos())["pagina"]=="triagem"),"guardar")
            p.matar(r)
            r = abrir(pasta,P,"retomada")
            t = r.textos()
            # 023: quem conta que o trabalho voltou é o abismo.
            onde = d.pilula_no_vao(t,"Você tinha um trabalho em andamento aqui")
            exigir(not onde,"restauração: " + onde)
            # O vão corta a página no meio: fechado o aviso, ela volta inteira.
            exigir(r.fechar_avisos(),"fechar o aviso")
            t = r.textos()
            cabeca(t)
            prova(totais(t)==[6,3,1],"6 restaurar")
            prova(ler(t,"nomeFornecedor2")=="FREIOS SERRA","6 reabrir")
            # O Tab seguinte entra na lista dos fornecedores, na primeira linha; o Enter abre essa.
            voltar_ao_primeiro_botao(r,t)
            tab(r,ordem[1:4])
            tecla("Tab")
            tecla("Return")
            prova(esperar(lambda: geo(r.textos(),"filtroFornecedorAtivo")) and r.tem(p.NOME_FORN),"6 Enter")
            cores=tema.cores_da_paleta(modo)
            barra(r.textos(),(1,0,5),cores)
            exigir(p.clicar_obj(r,"botaoVerTodos") and p.pronto(r),"tirar filtro")
            prova(not geo(r.textos(),"filtroFornecedorAtivo"),"6 todos")
            barra(r.textos(),(2,3,5),cores)
    finally:
        r.fechar()

def main():
    d.exigir_isolamento(p.TELA)
    exigir(not d.interfaces_fora_do_isolamento(),"rede")
    server = sp.Popen(tela_virtual.xvfb(p.TELA,"1940x1110x24"))
    falha = None
    try:
        time.sleep(1)
        exigir(server.poll() is None,"Xvfb")
        with tempfile.TemporaryDirectory() as raiz:
            if not caso or caso in ("9","antes"):
                comum(raiz)
            if not caso:
                for k,v,ns in (("filtroFornecedor",p.DOC_FORN,(1,0,5)),("chaveNfe","7"*44,(1,1,1))):
                    pasta=base(raiz,"A","dely") if k=="chaveNfe" else base(raiz,"A","cerejeira")
                    p.por_fora(pasta,"UPDATE xml_pendencia_identificacao SET chave_nfe='"+"7"*44+"' WHERE id IN ('cc','fr','n0');")
                    r=abrir(pasta,P,k,{k:v})
                    try:
                        barra(r.textos(),ns,tema.cores_da_paleta("dely" if k=="chaveNfe" else "cerejeira"))
                    finally:
                        r.fechar()
            for nome in ("ABCD" if not caso else "A" if caso=="antes" else "" if caso=="9" else caso):
                exigir(nome in "ABCD","base")
                for modo in tema.MODOS if not caso and nome=="A" else ["dely"]:
                    testar(raiz,nome,modo)
    except Falhou as erro:
        falha = erro
    finally:
        server.terminate()
        server.wait(8)
    exigir(placar.logs and not placar.errados,"ambiente")
    for path in placar.logs:
        exigir(not re.search("TypeError|ReferenceError|Binding loop|polish loop",Path(path).read_text(errors="replace")),path)
    if falha:
        print("XML1 FALHOU",falha)
        return 1
    print("XML1 OK",caso)
    return 0

if __name__=="__main__":
    raise SystemExit(main())
