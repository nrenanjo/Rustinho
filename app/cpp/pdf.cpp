#include "rustinho/cpp/pdf.h"

#include "rustinho/cpp/barras.h"

#include <algorithm>
#include <cmath>

#include <QtCore/QBuffer>
#include <QtCore/QDeadlineTimer>
#include <QtCore/QDir>
#include <QtCore/QFile>
#include <QtCore/QFileInfo>
#include <QtCore/QMarginsF>
#include <QtCore/QProcess>
#include <QtCore/QUrl>
#include <QtGui/QDesktopServices>
#include <QtGui/QFont>
#include <QtGui/QPageLayout>
#include <QtGui/QPageSize>
#include <QtGui/QPaintEngine>
#include <QtGui/QPdfWriter>
#include <QtGui/QTextDocument>

QByteArray rustinho_gerar_pdf(const QString& html, const QString& caminho)
{
    QBuffer buffer;
    if (!buffer.open(QIODevice::WriteOnly))
        return {};
    {
        QPdfWriter pdf(&buffer);
        pdf.setPageSize(QPageSize(QPageSize::A4));
        pdf.setPageMargins(QMarginsF(15, 15, 15, 15), QPageLayout::Millimeter);
        pdf.setResolution(300);
        pdf.setCreator(QStringLiteral("Rustinho"));
        pdf.setTitle(QFileInfo(caminho).completeBaseName());

        QTextDocument documento;
        documento.setDefaultFont(QFont(QStringLiteral("Source Sans 3"), 10));
        documento.setHtml(html);
        documento.print(&pdf);
    }
    return buffer.data();
}

// O lp recebe o PDF pela entrada padrão. Não precisa deixar um arquivo na
// pasta da loja para um pedido que perdeu a sessão enquanto esperava.
int rustinho_enviar_pdf(const QByteArray& pdf, int esperaMs, const std::function<bool(int)>& vigente)
{
    if (esperaMs <= 0)
        return -1;
    const QDeadlineTimer fim(esperaMs, Qt::PreciseTimer);
    // Dentro do mesmo prazo, deixar tempo para o sistema encerrar o processo parado.
    const auto prazo = fim - std::min(esperaMs / 10, 50);
    QProcess fila;
    fila.setStandardOutputFile(QProcess::nullDevice());
    fila.setStandardErrorFile(QProcess::nullDevice());
    fila.start(QStringLiteral("lp"), QStringList{QStringLiteral("-t"), QStringLiteral("Rustinho")});
    if (!fila.waitForStarted(int(prazo.remainingTime()))) {
        if (fila.state() != QProcess::NotRunning) {
            fila.kill();
            fila.waitForFinished(int(fim.remainingTime()));
        }
        return prazo.hasExpired() ? -1 : 0;
    }
    // A sessão pode ter mudado durante a partida. Conferir antes do primeiro byte.
    const bool autorizada = !prazo.hasExpired() && vigente(int(prazo.remainingTime()));
    if (!autorizada || prazo.hasExpired()) {
        fila.kill();
        fila.waitForFinished(int(fim.remainingTime()));
        return prazo.hasExpired() ? -1 : -2;
    }
    if (fila.write(pdf) != pdf.size()) {
        fila.kill();
        fila.waitForFinished(int(fim.remainingTime()));
        return 0;
    }
    fila.closeWriteChannel();
    if (!fila.waitForFinished(int(prazo.remainingTime())) && fila.state() != QProcess::NotRunning) {
        fila.kill();
        fila.waitForFinished(int(fim.remainingTime()));
        return -1;
    }
    return fila.exitStatus() == QProcess::NormalExit && fila.exitCode() == 0 && fila.bytesToWrite() == 0 ? 1 : 0;
}

bool rustinho_abrir_arquivo(const QString& caminho)
{
    return QDesktopServices::openUrl(QUrl::fromLocalFile(caminho));
}

// ---------------------------------------------------------------------------
// Etiquetas
// ---------------------------------------------------------------------------

#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QStringList>
#include <QtGui/QFontMetricsF>
#include <QtGui/QPainter>

namespace {

// Quebra o texto em até `maxLinhas` linhas que cabem em `largura`; a última
// ganha "..." se sobrar texto.
QStringList quebrar(const QString& texto, const QFontMetricsF& fm, double largura, int maxLinhas)
{
    QStringList linhas;
    const QStringList palavras = texto.simplified().split(QLatin1Char(' '), Qt::SkipEmptyParts);
    QString atual;
    int i = 0;
    for (; i < palavras.size(); ++i) {
        const QString tentativa = atual.isEmpty() ? palavras[i] : atual + QLatin1Char(' ') + palavras[i];
        if (fm.horizontalAdvance(tentativa) <= largura || atual.isEmpty()) {
            atual = tentativa;
        } else {
            linhas << atual;
            atual = palavras[i];
            if (linhas.size() == maxLinhas)
                break;
        }
    }
    if (linhas.size() < maxLinhas && !atual.isEmpty()) {
        linhas << atual;
        atual.clear();
        i = palavras.size();
    }
    if (!linhas.isEmpty()) {
        QString ultima = linhas.last();
        if (i < palavras.size() || fm.horizontalAdvance(ultima) > largura) {
            for (int j = i; j < palavras.size(); ++j)
                ultima += QLatin1Char(' ') + palavras[j];
            linhas.last() = fm.elidedText(ultima, Qt::ElideRight, largura);
        }
    }
    return linhas;
}

QFont fonte(double pontos, int peso)
{
    QFont f(QStringLiteral("Source Sans 3"));
    f.setPointSizeF(pontos);
    f.setWeight(static_cast<QFont::Weight>(peso));
    return f;
}

void desenharEtiqueta(QPainter& p, QPaintDevice* dispositivo, const QRectF& caixa, double dpmm, const QJsonObject& e)
{
    const double h = caixa.height() / dpmm; // altura em mm
    const bool pequena = h < 23.0;
    const bool grande = h > 30.0;
    const QString barras = e.value(QStringLiteral("barras")).toString();
    const bool comBarras = !barras.isEmpty();

    const double pad = 1.6 * dpmm;
    QRectF r = caixa.adjusted(pad, pad * 0.9, -pad, -pad * 0.8);
    const QColor tinta(0x2A, 0x26, 0x22);
    const QColor suave(0x5C, 0x53, 0x4A);
    p.setPen(tinta);

    double y = r.top();

    // Loja (opcional)
    const QString loja = e.value(QStringLiteral("loja")).toString();
    if (!loja.isEmpty()) {
        QFont f = fonte(pequena ? 4.5 : 5.5, QFont::DemiBold);
        f.setCapitalization(QFont::AllUppercase);
        f.setLetterSpacing(QFont::PercentageSpacing, 108);
        QFontMetricsF fm(f, dispositivo);
        p.setFont(f);
        p.setPen(suave);
        p.drawText(QPointF(r.left(), y + fm.ascent()), fm.elidedText(loja, Qt::ElideRight, r.width()));
        y += fm.height();
        p.setPen(tinta);
    }

    // Nome da peça
    {
        QFont f = fonte(pequena ? 6.2 : grande ? 9.0 : 7.4, QFont::DemiBold);
        QFontMetricsF fm(f, dispositivo);
        p.setFont(f);
        const int maxLinhas = pequena ? (comBarras ? 1 : 2) : 2;
        for (const QString& linha : quebrar(e.value(QStringLiteral("nome")).toString(), fm, r.width(), maxLinhas)) {
            p.drawText(QPointF(r.left(), y + fm.ascent()), linha);
            y += fm.lineSpacing() * 0.95;
        }
    }

    // Barras embaixo (com o número)
    double fundo = r.bottom();
    if (comBarras) {
        QFont ft = fonte(pequena ? 4.4 : grande ? 6.0 : 5.0, QFont::Normal);
        QFontMetricsF fmt(ft, dispositivo);
        const double alturaBarras = (pequena ? 5.0 : grande ? 11.0 : 6.6) * dpmm;
        const double topoBarras = r.bottom() - fmt.height() - alturaBarras;
        const int n = barras.size();
        const bool naImpressora = p.paintEngine()->type() != QPaintEngine::Pdf;
        const auto [modulo, x] = medirBarras(r.center().x(), caixa.width(), n, dpmm, naImpressora);
        int i = 0;
        while (i < n) {
            if (barras[i] == QLatin1Char('1')) {
                int j = i;
                while (j < n && barras[j] == QLatin1Char('1'))
                    ++j;
                p.fillRect(QRectF(x + i * modulo, topoBarras, (j - i) * modulo, alturaBarras), tinta);
                i = j;
            } else {
                ++i;
            }
        }
        const QString texto = e.value(QStringLiteral("textoBarras")).toString();
        const double larguraTexto = std::max(1.0, fmt.horizontalAdvance(texto));
        p.save();
        p.translate(r.center().x(), topoBarras + alturaBarras);
        p.scale(std::min(1.0, r.width() / larguraTexto), 1.0);
        p.setFont(ft);
        p.drawText(QPointF(-larguraTexto / 2, fmt.ascent()), texto);
        p.restore();
        fundo = topoBarras - 0.6 * dpmm;
    }

    // Preço (grande) e o código interno
    {
        QFont fp = fonte(pequena ? (comBarras ? 10.5 : 13.0) : grande ? (comBarras ? 17.0 : 22.0) : (comBarras ? 12.5 : 16.0), QFont::Bold);
        QFontMetricsF fmp(fp, dispositivo);
        QFont fc = fonte(pequena ? 4.6 : 5.6, QFont::Normal);
        QFontMetricsF fmc(fc, dispositivo);
        double base = comBarras ? fundo - fmp.descent() : std::max(y + fmp.ascent(), (y + r.bottom()) / 2.0 + fmp.ascent() / 2.0);
        if (base > fundo)
            base = fundo;
        const QString preco = e.value(QStringLiteral("preco")).toString();
        const QString codigo = e.value(QStringLiteral("codigo")).toString();
        const QString validade = e.value(QStringLiteral("validade")).toString();
        // Reserva o espaço da validade antes de ajustar o preço. Mesmo na
        // folha de 65, nenhum caractere da data ou do código pode sumir.
        const double larguraDireita = std::max(fmc.horizontalAdvance(codigo), fmc.horizontalAdvance(validade));
        const double coluna = std::min(larguraDireita, r.width() * 0.48);
        const double disponivel = r.width() - coluna - dpmm;
        const double escala = std::min(1.0, disponivel / std::max(1.0, fmp.horizontalAdvance(preco)));
        p.save();
        p.translate(r.left(), base);
        p.scale(escala, std::max(0.72, escala));
        p.setFont(fp);
        p.setPen(tinta);
        p.drawText(QPointF(0, 0), preco);
        p.restore();
        const auto direita = [&](const QString& texto, double altura, const QColor& cor) {
            const double largura = std::max(1.0, fmc.horizontalAdvance(texto));
            p.save();
            p.translate(r.right(), altura);
            p.scale(std::min(1.0, coluna / largura), 1.0);
            p.setFont(fc);
            p.setPen(cor);
            p.drawText(QPointF(-largura, 0), texto);
            p.restore();
        };
        if (!validade.isEmpty())
            direita(validade, base - fmc.height(), tinta);
        direita(codigo, base, suave);
    }
}

} // namespace

namespace {

// Desenha as folhas de etiquetas em qualquer "papel" (PDF ou impressora).
bool desenharFolhas(QPagedPaintDevice& dispositivo, double resolucao, const QJsonObject& raiz)
{
    const QJsonObject m = raiz.value(QStringLiteral("modelo")).toObject();
    const QJsonArray lista = raiz.value(QStringLiteral("etiquetas")).toArray();
    if (lista.isEmpty())
        return false;
    const int colunas = m.value(QStringLiteral("colunas")).toInt(3);
    const int linhas = m.value(QStringLiteral("linhas")).toInt(11);
    const double largura = m.value(QStringLiteral("largura")).toDouble();
    const double altura = m.value(QStringLiteral("altura")).toDouble();
    const double topo = m.value(QStringLiteral("topo")).toDouble() + raiz.value(QStringLiteral("ajusteY")).toDouble();
    const double esquerda = m.value(QStringLiteral("esquerda")).toDouble() + raiz.value(QStringLiteral("ajusteX")).toDouble();
    const double espacoH = m.value(QStringLiteral("espacoH")).toDouble();
    const double espacoV = m.value(QStringLiteral("espacoV")).toDouble();
    const int porFolha = colunas * linhas;

    QPainter p(&dispositivo);
    if (!p.isActive())
        return false;
    p.setRenderHint(QPainter::Antialiasing, false);
    p.setRenderHint(QPainter::TextAntialiasing, true);
    const double dpmm = resolucao / 25.4;
    int posicao = std::max(0, raiz.value(QStringLiteral("inicio")).toInt(1) - 1);
    for (const QJsonValue& v : lista) {
        if (posicao >= porFolha) {
            if (!dispositivo.newPage())
                return false;
            posicao = 0;
        }
        const int col = posicao % colunas;
        const int lin = posicao / colunas;
        const QRectF caixa((esquerda + col * (largura + espacoH)) * dpmm, (topo + lin * (altura + espacoV)) * dpmm,
                           largura * dpmm, altura * dpmm);
        p.save();
        p.setClipRect(caixa);
        desenharEtiqueta(p, &dispositivo, caixa, dpmm, v.toObject());
        p.restore();
        ++posicao;
    }
    return p.end();
}

} // namespace

QByteArray rustinho_pdf_de_etiquetas(const QString& json)
{
    const QJsonObject raiz = QJsonDocument::fromJson(json.toUtf8()).object();
    QBuffer buffer;
    if (!buffer.open(QIODevice::WriteOnly))
        return {};
    {
        QPdfWriter pdf(&buffer);
        pdf.setPageSize(QPageSize(QPageSize::A4));
        pdf.setPageMargins(QMarginsF(0, 0, 0, 0), QPageLayout::Millimeter);
        pdf.setResolution(600);
        pdf.setCreator(QStringLiteral("Rustinho"));
        pdf.setTitle(QStringLiteral("Etiquetas"));
        if (!desenharFolhas(pdf, pdf.resolution(), raiz))
            return {};
    }
    return buffer.data();
}

bool rustinho_gerar_etiquetas(const QString& json, const QString& caminho)
{
    const auto bytes = rustinho_pdf_de_etiquetas(json);
    QDir().mkpath(QFileInfo(caminho).absolutePath());
    QFile arquivo(caminho);
    return !bytes.isEmpty() && arquivo.open(QIODevice::WriteOnly)
        && arquivo.write(bytes) == bytes.size() && arquivo.flush();
}

// ---------------------------------------------------------------------------
// Impressão direta na impressora padrão (Windows; no Linux usa o "lp").
// ---------------------------------------------------------------------------

#ifdef Q_OS_WIN
#include <QtPrintSupport/QPrinter>
#include <QtPrintSupport/QPrinterInfo>

bool rustinho_imprimir_html(const QString& html)
{
    if (QPrinterInfo::defaultPrinter().isNull())
        return false;
    QPrinter impressora(QPrinter::HighResolution);
    impressora.setPageSize(QPageSize(QPageSize::A4));
    impressora.setPageMargins(QMarginsF(15, 15, 15, 15), QPageLayout::Millimeter);
    impressora.setDocName(QStringLiteral("Rustinho"));
    QTextDocument documento;
    documento.setDefaultFont(QFont(QStringLiteral("Source Sans 3"), 10));
    documento.setHtml(html);
    documento.print(&impressora);
    return impressora.printerState() != QPrinter::Error;
}

bool rustinho_imprimir_etiquetas(const QString& json)
{
    if (QPrinterInfo::defaultPrinter().isNull())
        return false;
    QPrinter impressora(QPrinter::HighResolution);
    impressora.setPageSize(QPageSize(QPageSize::A4));
    impressora.setFullPage(true);
    impressora.setPageMargins(QMarginsF(0, 0, 0, 0), QPageLayout::Millimeter);
    impressora.setDocName(QStringLiteral("Rustinho - etiquetas"));
    const QJsonObject raiz = QJsonDocument::fromJson(json.toUtf8()).object();
    return desenharFolhas(impressora, impressora.resolution(), raiz) && impressora.printerState() != QPrinter::Error;
}
#else
bool rustinho_imprimir_html(const QString&) { return false; }
bool rustinho_imprimir_etiquetas(const QString&) { return false; }
#endif
