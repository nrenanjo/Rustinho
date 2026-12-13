// T023 (016, D17, D35): o cartão do código de recuperação, desenhado em C++ com QPainter.
//
// O cartão segue o mockup do dono de 09/12 (contrato §9). É uma função pura: os mesmos dados dão os mesmos bytes.
// Não sorteia nada e não lê o relógio (a data vem do núcleo). As fontes saem dos recursos do programa (memória), sem
// fonte do sistema: o texto é desenhado como contorno, sem dica de grade, e a troca de fonte por falta de letra está
// desligada (NoFontMerging). Se a fonte resolvida não for a pedida, o cartão não sai.
//
// O desenhista não grava nada: a imagem volta para quem chamou (a T024 grava no destino escolhido; o modo de teste,
// só no build de teste, grava o PNG e o plano). O plano do desenho só existe com RUSTINHO_BUILD_DE_TESTE (o build.rs
// define com `--features build-de-teste`); no programa da loja as anotações não fazem nada.
#include "rustinho/cpp/cartao.h"

#include <algorithm>
#include <cmath>

#include <QtCore/QDate>
#include <QtCore/QFile>
#include <QtCore/QPointF>
#include <QtCore/QRectF>
#include <QtCore/QTime>
#include <QtCore/QRegularExpression>
#include <QtCore/QtGlobal>
#include <QtGui/QBrush>
#include <QtGui/QColor>
#include <QtGui/QFont>
#include <QtGui/QFontDatabase>
#include <QtGui/QFontInfo>
#include <QtGui/QFontMetricsF>
#include <QtGui/QGradient>
#include <QtGui/QPainter>
#include <QtGui/QPainterPath>
#include <QtGui/QPen>

namespace {

// --- Medidas do contrato §9 (cartão de 2400 × 1500) --------------------------------------------------------------
constexpr int TAMANHO_DOS_NOMES = 48; // "<loja> · <computador>": começa em 48 px...
constexpr int MINIMO_DOS_NOMES = 32;  // ...encolhe até 32 px e, depois, corta com "…"
constexpr qreal LARGURA_DOS_NOMES = 1180;
constexpr qreal CENTRO_DA_DIREITA = 1568; // o centro da caixa do código
constexpr qreal CENTRO_DO_ARCO = 465;
constexpr int LADO_MAXIMO_DO_QR = 594; // com a zona silenciosa: 24,75% da largura (o dono: no máximo 30%)
constexpr qreal CENTRO_DO_QR_Y = 813;
constexpr qreal LADO_DA_MARCA = 184;   // a logo no alto do arco: de y 248 a 432, acima do "RUSTINHO"
constexpr qreal MARCA_DO_FUNDO = 0.22; // a logo grande e apagada atrás do lado direito

const QString FAMILIA_SERIFADA = QStringLiteral("Cormorant Garamond Ajustada");
// D58 (dono, 13/12): a cursiva do título é a Edu NSW ACT Cursive (OFL 1.1), no lugar da Great Vibes.
const QString FAMILIA_CURSIVA = QStringLiteral("Edu NSW ACT Cursive");
const QString FAMILIA_FIXA = QStringLiteral("JetBrains Mono");

constexpr qreal PI = 3.14159265358979323846;

// Uma cor do contrato (0xRRGGBB), com a transparência pedida.
QColor cor(QRgb rgb, int alfa = 255)
{
    QColor c = QColor::fromRgb(rgb);
    c.setAlpha(alfa);
    return c;
}

// --- Fontes embutidas --------------------------------------------------------------------------------------------

// Registra um arquivo de fonte dos recursos (memória) e diz se ele trouxe a família esperada.
bool registrar(const QString& arquivo, const QString& familia)
{
    QFile f(QStringLiteral(":/qt/qml/rustinho/fontes/") + arquivo);
    if (!f.open(QIODevice::ReadOnly))
        return false;
    const int id = QFontDatabase::addApplicationFontFromData(f.readAll());
    return id >= 0 && QFontDatabase::applicationFontFamilies(id).contains(familia);
}

// Uma vez por execução; precisa do QGuiApplication já criado.
bool fontesProntas()
{
    static const bool prontas = [] {
        bool ok = true;
        for (const char* arquivo : {"CormorantGaramondAjustada-Medium.ttf", "CormorantGaramondAjustada-SemiBold.ttf",
                                    "CormorantGaramondAjustada-MediumItalic.ttf"})
            ok = registrar(QLatin1String(arquivo), FAMILIA_SERIFADA) && ok;
        ok = registrar(QStringLiteral("EduNSWACTCursive-Regular.ttf"), FAMILIA_CURSIVA) && ok;
        ok = registrar(QStringLiteral("JetBrainsMono.ttf"), FAMILIA_FIXA) && ok;
        return ok;
    }();
    return prontas;
}

QFont fonte(const QString& familia, int peso, bool italico, int px, qreal espacamento = 0)
{
    QFont f;
    f.setFamilies({familia});
    f.setPixelSize(px);
    f.setWeight(static_cast<QFont::Weight>(peso));
    f.setItalic(italico);
    f.setStyleStrategy(static_cast<QFont::StyleStrategy>(QFont::NoFontMerging | QFont::PreferOutline));
    f.setHintingPreference(QFont::PreferNoHinting);
    f.setKerning(true);
    if (espacamento != 0)
        f.setLetterSpacing(QFont::AbsoluteSpacing, espacamento);
    return f;
}

QFont serifada(int peso, bool italico, int px, qreal espacamento = 0)
{
    return fonte(FAMILIA_SERIFADA, peso, italico, px, espacamento);
}

// O código: JetBrains Mono no peso 600 (eixo wght da fonte variável).
QFont fonteDoCodigo(int px)
{
    QFont f = fonte(FAMILIA_FIXA, 400, false, px);
#if QT_VERSION >= QT_VERSION_CHECK(6, 7, 0)
    f.setVariableAxis(QFont::Tag("wght"), 600);
#else
    f.setWeight(QFont::DemiBold);
#endif
    return f;
}

#ifdef RUSTINHO_BUILD_DE_TESTE
// Só o plano do build de teste diz a fonte; o programa da loja não tem o plano.
QString nomeDaFonte(const QFont& f)
{
    return f.families().value(0) + QLatin1Char(' ') + QString::number(f.weight()) +
           (f.italic() ? QStringLiteral(" itálico") : QString());
}
#endif

qreal largura(const QFont& f, const QString& t)
{
    return QFontMetricsF(f).horizontalAdvance(t);
}

QString semEspacoNoFim(QString s)
{
    while (!s.isEmpty() && s.back().isSpace())
        s.chop(1);
    return s;
}

// Tira uma letra do fim (as duas metades de um par substituto juntas).
QString semAUltimaLetra(QString s)
{
    s.chop(s.size() >= 2 && s.back().isLowSurrogate() ? 2 : 1);
    return s;
}

// O corte do contrato §9: tira as letras do fim e o espaço que sobrar, e põe "…", até caber em `maximo`.
QString cortar(const QFont& f, const QString& t, qreal maximo)
{
    if (largura(f, t) <= maximo)
        return t;
    const QString reticencias(QChar(0x2026));
    QString s = t;
    while (!s.isEmpty()) {
        s = semAUltimaLetra(s);
        const QString r = semEspacoNoFim(s) + reticencias;
        if (largura(f, r) <= maximo)
            return r;
    }
    return reticencias;
}

// --- O plano do desenho (só no build de teste) -------------------------------------------------------------------

#ifdef RUSTINHO_BUILD_DE_TESTE
using Plano = PlanoDoCartao;
#else
struct Plano {}; // o programa da loja não tem o plano: as anotações não fazem nada
#endif

// --- Quem desenha ------------------------------------------------------------------------------------------------

struct Pintor {
    QPainter& p;
    Plano* plano;
    bool fonteErrada = false;

    // Anota uma peça no plano. `cor`: a tinta ou a borda; `base` e `avanco` só nos textos.
    void anotar(const QString& id, const QString& tipo, const QRectF& caixa, const QString& cor,
                const QString& texto = QString(), const QFont* f = nullptr, qreal base = -1, qreal avanco = -1)
    {
#ifdef RUSTINHO_BUILD_DE_TESTE
        if (!plano)
            return;
        ItemDoPlano item;
        item.id = id;
        item.tipo = tipo;
        item.texto = texto;
        item.cor = cor;
        item.caixa = caixa;
        item.base = base;
        item.avanco = avanco;
        if (f) {
            item.fonte = nomeDaFonte(*f);
            item.px = f->pixelSize();
        }
        plano->append(item);
#else
        (void)id;
        (void)tipo;
        (void)caixa;
        (void)cor;
        (void)texto;
        (void)f;
        (void)base;
        (void)avanco;
#endif
    }

    // O contorno do texto com a linha de base em `base`. `centro`: `x` é o centro da tinta; senão, a borda esquerda.
    QPainterPath contorno(const QFont& f, const QString& t, qreal x, qreal base, bool centro)
    {
        if (QFontInfo(f).family() != f.families().value(0))
            fonteErrada = true; // nunca uma fonte do sistema no lugar
        QPainterPath c;
        c.addText(0, 0, f, t);
        c.setFillRule(Qt::WindingFill);
        const QRectF tinta = c.boundingRect();
        c.translate(centro ? x - (tinta.left() + tinta.width() / 2) : x, base);
        return c;
    }

    QRectF texto(const QString& id, const QFont& f, const QString& t, qreal x, qreal base, const QColor& tinta,
                 bool centro = true)
    {
        const QPainterPath c = contorno(f, t, x, base, centro);
        p.fillPath(c, tinta);
        anotar(id, QStringLiteral("texto"), c.boundingRect(), tinta.name(), t, &f, base, largura(f, t));
        return c.boundingRect();
    }
};

QPen pontilhado(const QColor& c, qreal espessura)
{
    QPen pen(c, espessura, Qt::CustomDashLine, Qt::RoundCap);
    pen.setDashPattern({0.01, 3.2});
    return pen;
}

// Estrela de quatro pontas (as pontas no alto, embaixo e dos lados).
QPainterPath estrela(const QPointF& c, qreal r)
{
    const qreal k = r * 0.14;
    QPainterPath s;
    s.moveTo(c.x(), c.y() - r);
    s.quadTo(c.x() + k, c.y() - k, c.x() + r, c.y());
    s.quadTo(c.x() + k, c.y() + k, c.x(), c.y() + r);
    s.quadTo(c.x() - k, c.y() + k, c.x() - r, c.y());
    s.quadTo(c.x() - k, c.y() - k, c.x(), c.y() - r);
    s.closeSubpath();
    return s;
}

// Lua crescente (a lua da marca): um círculo menos outro deslocado.
QPainterPath crescente(const QPointF& c, qreal r)
{
    QPainterPath cheia;
    cheia.addEllipse(c, r, r);
    QPainterPath sombra;
    sombra.addEllipse(QPointF(c.x() + r * 0.45, c.y() - r * 0.25), r * 0.85, r * 0.85);
    return cheia.subtracted(sombra);
}

// O arco do lado esquerdo: topo em meia-lua e a base com cantos redondos.
QPainterPath arco(qreal x0, qreal x1, qreal topo, qreal base, qreal raioDaBase)
{
    const qreal r = (x1 - x0) / 2;
    QPainterPath a;
    a.moveTo(x0, topo + r);
    a.arcTo(QRectF(x0, topo, 2 * r, 2 * r), 180, -180);
    a.lineTo(x1, base - raioDaBase);
    a.arcTo(QRectF(x1 - 2 * raioDaBase, base - 2 * raioDaBase, 2 * raioDaBase, 2 * raioDaBase), 0, -90);
    a.lineTo(x0 + raioDaBase, base);
    a.arcTo(QRectF(x0, base - 2 * raioDaBase, 2 * raioDaBase, 2 * raioDaBase), 270, -90);
    a.closeSubpath();
    return a;
}

// A marca do Rustinho (a logo do dono de 12/12, D57: a pérola furta-cor na lua rosa de borda dourada). É a mesma
// imagem dos ícones, gerada da logo por identidade/gerar_icones_logo.py; 640 px, para não ampliar no fundo.
const QImage& imagemDaMarca()
{
    static const QImage marca(QStringLiteral(":/qt/qml/rustinho/icone/rustinho-grande.png"));
    return marca;
}

// Desenha a marca num quadrado de `lado` px com centro em c; `opacidade` apaga a imagem inteira (a cópia grande do
// fundo). Devolve onde ela ficou; vazio se a imagem faltar nos recursos.
QRectF desenharMarca(QPainter& p, const QPointF& c, qreal lado, qreal opacidade)
{
    const QImage& marca = imagemDaMarca();
    if (marca.isNull())
        return {};
    const QRectF onde(c.x() - lado / 2, c.y() - lado / 2, lado, lado);
    p.save();
    p.setOpacity(opacidade);
    p.drawImage(onde, marca);
    p.restore();
    return onde;
}

void desenharFundo(QPainter& p)
{
    QLinearGradient degrade(0, 0, LARGURA_DO_CARTAO, ALTURA_DO_CARTAO);
    degrade.setColorAt(0, cor(0xe2cafd));
    degrade.setColorAt(0.5, cor(0xfff6fd));
    degrade.setColorAt(1, cor(0xfdd0f0));
    p.fillRect(QRectF(0, 0, LARGURA_DO_CARTAO, ALTURA_DO_CARTAO), degrade);

    // O desenho de segurança (guilhoché) atrás do lado direito: 36 curvas fixas, sem sorteio.
    p.setBrush(Qt::NoBrush);
    p.setPen(QPen(cor(0xb08cd8, 30), 1.5));
    const QPointF centro(1570, 760);
    constexpr int CURVAS = 36;
    constexpr int PONTOS = 720;
    for (int k = 0; k < CURVAS; ++k) {
        const qreal fase = 2 * PI * k / CURVAS;
        QPainterPath curva;
        for (int i = 0; i <= PONTOS; ++i) {
            const qreal t = 2 * PI * i / PONTOS;
            const qreal r = 500 + 45 * std::sin(7 * t + fase) + 25 * std::sin(13 * t - 2 * fase);
            const QPointF ponto(centro.x() + r * std::cos(t), centro.y() + r * 0.62 * std::sin(t));
            if (i == 0)
                curva.moveTo(ponto);
            else
                curva.lineTo(ponto);
        }
        p.drawPath(curva);
    }

    // A marca grande e apagada no centro do lado direito.
    desenharMarca(p, QPointF(1560, 780), 640, MARCA_DO_FUNDO);

    // A moldura fina e o contorno pontilhado por dentro.
    p.setBrush(Qt::NoBrush);
    p.setPen(QPen(cor(0xc56cba), 3));
    p.drawRoundedRect(QRectF(40, 40, 2320, 1420), 64, 64);
    p.setPen(pontilhado(cor(0xa46cca), 3));
    p.drawRoundedRect(QRectF(76, 76, 2248, 1348), 44, 44);

    // As estrelas: quatro nos cantos e algumas pequenas.
    p.setPen(Qt::NoPen);
    p.setBrush(cor(0xd40a92));
    for (const QPointF& c : {QPointF(145, 145), QPointF(2255, 145), QPointF(145, 1357), QPointF(2255, 1357)})
        p.drawPath(estrela(c, 18));
    p.setBrush(cor(0xd40a92, 150));
    for (const QPointF& c : {QPointF(960, 375), QPointF(2205, 495), QPointF(903, 1035), QPointF(2238, 990)})
        p.drawPath(estrela(c, 10));

    // A linha pontilhada vertical que separa as duas metades.
    p.setPen(pontilhado(cor(0xb490da), 3));
    p.drawLine(QPointF(849, 180), QPointF(849, 1320));
}

// Um traço fino que some nas pontas.
void traco(QPainter& p, qreal x0, qreal x1, qreal y)
{
    QLinearGradient g(x0, y, x1, y);
    g.setColorAt(0, cor(0xc77dd0, 0));
    g.setColorAt(0.5, cor(0xc77dd0));
    g.setColorAt(1, cor(0xc77dd0, 0));
    p.fillRect(QRectF(x0, y - 1, x1 - x0, 2), g);
}

bool desenharEsquerda(Pintor& pintor, const QStringList& matriz)
{
    QPainter& p = pintor.p;
    p.setPen(pontilhado(cor(0xb795d1), 3));
    p.setBrush(Qt::NoBrush);
    p.drawPath(arco(145, 785, 205, 1295, 60));
    p.setPen(QPen(cor(0xc766b6), 3));
    p.setBrush(cor(0xffffff));
    p.drawPath(arco(165, 765, 225, 1275, 40));

    // A marca no alto do arco: a logo (D57).
    const QRectF ondeMarca = desenharMarca(p, QPointF(CENTRO_DO_ARCO, 340), LADO_DA_MARCA, 1.0);
    if (ondeMarca.isEmpty())
        return false;
    pintor.anotar(QStringLiteral("marca"), QStringLiteral("marca"), ondeMarca, QString());
    pintor.texto(QStringLiteral("rustinho"), serifada(600, false, 32, 11), QStringLiteral("RUSTINHO"), CENTRO_DO_ARCO,
                 478, cor(0x2d0a5c));
    traco(p, 320, 610, 511);

    // O QR: os módulos da matriz que veio do núcleo, na cor escura da marca, sobre branco.
    const int n = matriz.size();
    const int modulo = LADO_MAXIMO_DO_QR / n;
    const int lado = modulo * n;
    const int x0 = static_cast<int>(std::lround(CENTRO_DO_ARCO - lado / 2.0));
    const int y0 = static_cast<int>(std::lround(CENTRO_DO_QR_Y - lado / 2.0));
    p.fillRect(QRect(x0, y0, lado, lado), cor(0xffffff));
    const QColor escuro = cor(0x2a0a52);
    for (int y = 0; y < n; ++y)
        for (int x = 0; x < n; ++x)
            if (matriz.at(y).at(x) == QLatin1Char('1'))
                p.fillRect(QRect(x0 + x * modulo, y0 + y * modulo, modulo, modulo), escuro);
    pintor.anotar(QStringLiteral("qr"), QStringLiteral("qr"), QRectF(x0, y0, lado, lado), escuro.name(),
                  QString::number(modulo));

    pintor.texto(QStringLiteral("legenda_do_qr"), serifada(500, true, 40), QStringLiteral("o mesmo código, em QR"),
                 CENTRO_DO_ARCO, 1150, cor(0x3f1470));  // 1150, e não 1122 do mockup: fora da zona quieta do QR
    p.setPen(Qt::NoPen);
    p.setBrush(cor(0xc77dd0));
    p.drawPath(estrela(QPointF(CENTRO_DO_ARCO - 40, 1193), 9));
    p.drawPath(crescente(QPointF(CENTRO_DO_ARCO, 1193), 11));
    p.drawPath(estrela(QPointF(CENTRO_DO_ARCO + 40, 1193), 9));
    return true;
}

// O que coube da loja e do computador, e em que tamanho.
struct Nomes {
    int px = TAMANHO_DOS_NOMES;
    QString loja;
    QString computador;
};

QFont fonteDosNomes(int px)
{
    return serifada(500, true, px);
}

// Revisão da T023, A-4 e A-8: o nome como o cartão consegue escrever. O acento solto (combinante) junta-se à letra
// (NFC); quebras de linha, tabulações e outros controles viram espaço; a letra que a fonte dos nomes não tem (emoji,
// ideograma, símbolo) sai, em vez de virar um quadradinho (com NoFontMerging nenhuma outra fonte a desenha); os
// espaços repetidos viram um. Só as 200 primeiras letras: o corte mede letra a letra, e um nome enorme (que nunca
// cabe) só gastaria tempo.
constexpr int LETRAS_MAXIMAS_DO_NOME = 200;

QString nomeParaOCartao(const QString& nome)
{
    const QFontMetricsF m(fonteDosNomes(TAMANHO_DOS_NOMES));
    const QList<uint> letras = nome.normalized(QString::NormalizationForm_C).toUcs4();
    QString s;
    for (qsizetype i = 0; i < letras.size() && i < LETRAS_MAXIMAS_DO_NOME; ++i) {
        const char32_t c = letras.at(i);
        if (QChar::isSpace(c) || QChar::category(c) == QChar::Other_Control)
            s += QLatin1Char(' ');
        else if (m.inFontUcs4(c))
            s += QString::fromUcs4(&c, 1);
    }
    return s.simplified();
}

const QString SEPARADOR = QStringLiteral(" · ");

QString linhaDosNomes(const QString& loja, const QString& computador)
{
    if (computador.isEmpty())
        return loja;
    if (loja.isEmpty())
        return computador;
    return loja + SEPARADOR + computador;
}

// Os nomes compridos (contrato §9): o tamanho encolhe de 1 em 1 px, de 48 até 32. Em 32 px, com L = 1180 − a largura
// de " · " (sem computador, L = 1180): se os dois nomes passam de L/2, cada um é cortado em L/2; senão, só o mais
// comprido é cortado, até a linha caber. O código, o QR e os selos não dependem disto.
Nomes ajustarNomes(const QString& loja, const QString& computador)
{
    Nomes n;
    n.loja = loja;
    n.computador = computador;
    for (int px = TAMANHO_DOS_NOMES; px >= MINIMO_DOS_NOMES; --px) {
        n.px = px;
        if (largura(fonteDosNomes(px), linhaDosNomes(loja, computador)) <= LARGURA_DOS_NOMES)
            return n;
    }
    const QFont f = fonteDosNomes(MINIMO_DOS_NOMES);
    const bool doisNomes = !loja.isEmpty() && !computador.isEmpty();
    const qreal sobra = LARGURA_DOS_NOMES - (doisNomes ? largura(f, SEPARADOR) : 0);
    const qreal wl = largura(f, loja);
    const qreal wc = largura(f, computador);
    if (doisNomes && wl > sobra / 2 && wc > sobra / 2) {
        n.loja = cortar(f, loja, sobra / 2);
        n.computador = cortar(f, computador, sobra / 2);
    } else if (wl >= wc) {
        n.loja = cortar(f, loja, sobra - (doisNomes ? wc : 0));
    } else {
        n.computador = cortar(f, computador, sobra - (doisNomes ? wl : 0));
    }
    return n;
}

void desenharNomes(Pintor& pintor, const Nomes& nomes)
{
    const QFont f = fonteDosNomes(nomes.px);
    const QString linha = linhaDosNomes(nomes.loja, nomes.computador);
    const QColor tinta = cor(0x4e1a86);
    const QRectF r = pintor.texto(QStringLiteral("nomes"), f, linha, CENTRO_DA_DIREITA, 550, tinta);
    // As duas partes, para o roteiro de teste (a posição de cada uma sai da largura da linha).
    const qreal esquerda = CENTRO_DA_DIREITA - largura(f, linha) / 2;
    const qreal wl = largura(f, nomes.loja);
    const qreal wc = largura(f, nomes.computador);
    pintor.anotar(QStringLiteral("loja"), QStringLiteral("texto"), QRectF(esquerda, r.top(), wl, r.height()),
                  tinta.name(), nomes.loja, &f, 550, wl);
    pintor.anotar(QStringLiteral("computador"), QStringLiteral("texto"),
                  QRectF(esquerda + largura(f, linha) - wc, r.top(), wc, r.height()), tinta.name(), nomes.computador,
                  &f, 550, wc);
}

void desenharCodigo(Pintor& pintor, const QString& codigo, const QRectF& caixa, int tamanho)
{
    QPainter& p = pintor.p;
    const QColor borda = cor(0xd07fb9);
    p.setPen(QPen(borda, 2));
    p.setBrush(cor(0xffffff, 110));
    p.drawRoundedRect(caixa, 62, 62);
    const QRectF dentro = caixa.adjusted(18, 18, -18, -18); // (941, 633, 1254, 180)
    p.setPen(QPen(cor(0xd9c7ea), 2));
    p.setBrush(cor(0xffffff));
    p.drawRoundedRect(dentro, 46, 46);
    pintor.anotar(QStringLiteral("caixa_do_codigo"), QStringLiteral("caixa"), caixa, borda.name());
    pintor.anotar(QStringLiteral("caixa_de_dentro"), QStringLiteral("caixa"), dentro, QStringLiteral("#ffffff"));
    pintor.texto(QStringLiteral("legenda_do_codigo"), serifada(500, false, 28, 16),
                 QStringLiteral("CÓDIGO DE RECUPERAÇÃO"), CENTRO_DA_DIREITA, dentro.top() + 53, cor(0x6e3a9c));

    // Largura fixa: cada letra no seu passo; os 4 hífens na cor de destaque. O tamanho nunca encolhe.
    const QFont f = fonteDoCodigo(tamanho);
    if (QFontInfo(f).family() != FAMILIA_FIXA)
        pintor.fonteErrada = true;
    const qreal passo = largura(f, QStringLiteral("0"));
    const qreal x0 = CENTRO_DA_DIREITA - passo * codigo.size() / 2;
    const qreal base = dentro.top() + 150; // 783
    const QColor letras = cor(0x220845);
    const QColor destaque = cor(0xd40a92);
    QPainterPath grupos;
    grupos.setFillRule(Qt::WindingFill);
    int hifen = 0;
    for (int i = 0; i < codigo.size(); ++i) {
        QPainterPath letra;
        letra.addText(x0 + i * passo, base, f, QString(codigo.at(i)));
        letra.setFillRule(Qt::WindingFill);
        if (codigo.at(i) == QLatin1Char('-')) {
            p.fillPath(letra, destaque);
            pintor.anotar(QStringLiteral("hifen_%1").arg(++hifen), QStringLiteral("texto"), letra.boundingRect(),
                          destaque.name(), QStringLiteral("-"), &f, base, passo);
        } else {
            grupos.addPath(letra);
        }
    }
    p.fillPath(grupos, letras);
    pintor.anotar(QStringLiteral("codigo"), QStringLiteral("texto"), grupos.boundingRect(), letras.name(), codigo, &f,
                  base, passo * codigo.size());
}

void desenharSelos(Pintor& pintor)
{
    QPainter& p = pintor.p;
    const QFont f = serifada(600, false, 28, 6);
    const QRectF cheio(951, 1143, 354, 70);
    const QColor roxo = cor(0x541a82);
    p.setPen(Qt::NoPen);
    p.setBrush(roxo);
    p.drawRoundedRect(cheio, 35, 35);
    pintor.anotar(QStringLiteral("selo_confidencial"), QStringLiteral("selo"), cheio, roxo.name());
    pintor.texto(QStringLiteral("texto_confidencial"), f, QStringLiteral("CONFIDENCIAL"), cheio.center().x(), 1190,
                 cor(0xfbf3ff));
    const QRectF vazado(1341, 1143, 843, 70);
    const QColor borda = cor(0xac62bb);
    p.setPen(QPen(borda, 2.5));
    p.setBrush(cor(0xffffff, 90));
    p.drawRoundedRect(vazado, 35, 35);
    pintor.anotar(QStringLiteral("selo_outra_vez"), QStringLiteral("selo"), vazado, borda.name());
    pintor.texto(QStringLiteral("texto_outra_vez"), f, QStringLiteral("ESTE CÓDIGO NÃO APARECE OUTRA VEZ"),
                 vazado.center().x(), 1190, cor(0x2d0a5c));
}

// O código exatamente como o `ver` devolve: 5 grupos de 4 do alfabeto (sem I, L, O e U), com hífens; sem espaço.
bool codigoValido(const QString& codigo)
{
    static const QRegularExpression formato(
        // Revisão da T023, A-5: \A e \z, e não ^ e $ (o $ aceita um "\n" no fim).
        QStringLiteral("\\A[0-9A-HJKMNP-TV-Z]{4}(-[0-9A-HJKMNP-TV-Z]{4}){4}\\z"));
    return formato.match(codigo).hasMatch();
}

// Quadrada, só '0' e '1', de 21 (o menor QR) até 594 módulos (cada módulo com pelo menos 1 px).
bool matrizValida(const QStringList& matriz)
{
    const int n = matriz.size();
    if (n < 21 || n > LADO_MAXIMO_DO_QR)
        return false;
    for (const QString& linha : matriz) {
        if (linha.size() != n)
            return false;
        for (const QChar c : linha)
            if (c != QLatin1Char('0') && c != QLatin1Char('1'))
                return false;
    }
    return true;
}

} // namespace

QString rustinho_cartao_gerado_em(const QString& geradoEm)
{
    // Revisão da T023, A-5: \A e \z (o $ aceita um "\n" no fim); [0-9] deixa explícito que só valem os algarismos ASCII.
    static const QRegularExpression formato(
        QStringLiteral("\\A([0-9]{4})-([0-9]{2})-([0-9]{2}) ([0-9]{2}):([0-9]{2})\\z"));
    const QRegularExpressionMatch m = formato.match(geradoEm);
    if (!m.hasMatch())
        return {};
    const int ano = m.captured(1).toInt();
    const int mes = m.captured(2).toInt();
    const int dia = m.captured(3).toInt();
    // Só confere se a data e a hora existem (31/04, 30/02, 24:00 não): não lê o relógio nem o idioma do sistema.
    if (!QDate::isValid(ano, mes, dia) || !QTime::isValid(m.captured(4).toInt(), m.captured(5).toInt(), 0))
        return {};
    static const QStringList meses = {
        QStringLiteral("JANEIRO"), QStringLiteral("FEVEREIRO"), QStringLiteral("MARÇO"),    QStringLiteral("ABRIL"),
        QStringLiteral("MAIO"),    QStringLiteral("JUNHO"),     QStringLiteral("JULHO"),    QStringLiteral("AGOSTO"),
        QStringLiteral("SETEMBRO"), QStringLiteral("OUTUBRO"),  QStringLiteral("NOVEMBRO"), QStringLiteral("DEZEMBRO")};
    const QString hora = m.captured(4) + QLatin1Char(':') + m.captured(5);
    return QStringLiteral("GERADO EM %1 DE %2 DE %3 · %4")
        .arg(QString::number(dia), meses.at(mes - 1), m.captured(1), hora);
}

namespace {

QImage desenhar(const DadosDoCartao& d, Plano* plano)
{
    // O código e a data exatamente como vieram; os nomes sem espaço em volta.
    const QString& codigo = d.codigo;
    const QString loja = d.loja.trimmed();
    const QString computador = d.computador.trimmed();
    const QString gerado = rustinho_cartao_gerado_em(d.geradoEm);
    if (!fontesProntas() || imagemDaMarca().isNull() || !codigoValido(codigo) || !matrizValida(d.matriz) ||
        gerado.isEmpty())
        return {};

    QImage imagem(LARGURA_DO_CARTAO, ALTURA_DO_CARTAO, QImage::Format_RGB32);
    imagem.fill(Qt::white);
    Plano itens;
    bool ok = true;
    bool fonteErrada = false;
    {
        QPainter p(&imagem);
        p.setRenderHint(QPainter::Antialiasing, true);
        p.setRenderHint(QPainter::SmoothPixmapTransform, true);
        Pintor pintor{p, plano ? &itens : nullptr};

        desenharFundo(p);
        ok = desenharEsquerda(pintor, d.matriz);

        // O lado direito, de cima para baixo.
        pintor.texto(QStringLiteral("copia_da_loja"), serifada(600, false, 32, 9),
                     QStringLiteral("CÓPIA DE SEGURANÇA DA LOJA"), CENTRO_DA_DIREITA, 240, cor(0x2d0a5c));
        traco(p, CENTRO_DA_DIREITA - 170, CENTRO_DA_DIREITA + 170, 273);
        {
            // D58: 96 px. A Edu é uma letra escolar, mais larga que a Great Vibes: em 96 px o título ocupa ~977 px,
            // a mesma largura dos 150 px da Great Vibes (~991 px), bem dentro da caixa do código (1290 px).
            const QFont f = fonte(FAMILIA_CURSIVA, 400, false, 96);
            const QString t = QStringLiteral("Código de recuperação");
            const QPainterPath titulo = pintor.contorno(f, t, CENTRO_DA_DIREITA, 450, true);
            const QRectF r = titulo.boundingRect();
            const QColor de = cor(0x42107a);
            const QColor ate = cor(0xa8158f);
            QLinearGradient roxo(r.left(), 0, r.right(), 0);
            roxo.setColorAt(0, de);
            roxo.setColorAt(1, ate);
            p.fillPath(titulo, roxo);
            const QString degrade = de.name() + QLatin1Char('>') + ate.name();
            pintor.anotar(QStringLiteral("titulo"), QStringLiteral("texto"), r, degrade, t, &f, 450, largura(f, t));
        }

        // A-4 e A-8: o nome limpo pelo que a fonte escreve (as fontes já estão registradas aqui).
        const Nomes nomes = ajustarNomes(nomeParaOCartao(loja), nomeParaOCartao(computador));
        desenharNomes(pintor, nomes);

        // O código, a caixa, o QR e os selos têm lugar e tamanho fixos: o nome comprido não mexe neles.
        const QRectF caixaDoCodigo(923, 615, 1290, 216);
        const int tamanhoDoCodigo = 80;
        desenharCodigo(pintor, codigo, caixaDoCodigo, tamanhoDoCodigo);

        const QFont paragrafo = serifada(500, true, 44);
        const QStringList linhas = {QStringLiteral("Guarde num lugar seguro, longe do computador."),
                                    QStringLiteral("Se a senha de gerente for esquecida, ele permite"),
                                    QStringLiteral("restaurar a cópia de segurança da loja.")};
        for (int i = 0; i < linhas.size(); ++i)
            pintor.texto(QStringLiteral("paragrafo_%1").arg(i + 1), paragrafo, linhas.at(i), CENTRO_DA_DIREITA,
                         932 + 66 * i, cor(0x2e0c58));

        desenharSelos(pintor);

        pintor.texto(QStringLiteral("gerado"), serifada(500, false, 26, 12), gerado, CENTRO_DA_DIREITA, 1302,
                     cor(0x4a1f7a));
        fonteErrada = pintor.fonteErrada;
    }
    if (!ok || fonteErrada)
        return {};
#ifdef RUSTINHO_BUILD_DE_TESTE
    if (plano)
        *plano = itens;
#endif
    return imagem;
}

} // namespace

QImage rustinho_desenhar_cartao(const DadosDoCartao& dados)
{
    return desenhar(dados, nullptr);
}

#ifdef RUSTINHO_BUILD_DE_TESTE
QImage rustinho_desenhar_cartao_com_plano(const DadosDoCartao& dados, PlanoDoCartao* plano)
{
    return desenhar(dados, plano);
}
#endif
