// Usa a função interna de desenho sem expor uma entrada de teste no programa.
#include "rustinho/cpp/pdf.cpp"
#include <QtGui/QGuiApplication>
#include <QtGui/QPaintEngine>

class RecusaNoFim : public QPaintEngine
{
public:
    bool terminou = false;
    bool begin(QPaintDevice *) override { return true; }
    bool end() override { terminou = true; return false; }
    Type type() const override { return User; }
    void updateState(const QPaintEngineState &) override {}
    void drawPixmap(const QRectF &, const QPixmap &, const QRectF &) override {}
    void drawTextItem(const QPointF &, const QTextItem &) override {}
};

class Folha : public QPdfWriter
{
public:
    using QPdfWriter::QPdfWriter;
    QPaintEngine *motor = nullptr;
    QPaintEngine *paintEngine() const override { return motor ? motor : QPdfWriter::paintEngine(); }
    bool recusar = false;
    int trocas = 0;

    bool newPage() override
    {
        ++trocas;
        return !recusar && QPdfWriter::newPage();
    }
};

// Mede a tinta na faixa das barras. A primeira e a última são pretas.
static bool conferirBarras(double largura, double altura, double alturaBarras, int n)
{
    const double dpmm = 600 / 25.4;
    const QRectF caixa(0, 0, largura * dpmm, altura * dpmm);
    QImage folha(caixa.toAlignedRect().size(), QImage::Format_Grayscale8);
    folha.setDotsPerMeterX(qRound(dpmm * 1000));
    folha.setDotsPerMeterY(qRound(dpmm * 1000));
    folha.fill(Qt::white);
    QPainter p(&folha);
    desenharEtiqueta(p, &folha, caixa, dpmm, {{"barras", "1" + QString(n - 2, '0') + "1"}});
    p.end();
    int esquerda = folha.width(), direita = 0, linhas = 0;
    for (int y = 0; y < folha.height(); ++y) {
        const auto linha = folha.constScanLine(y);
        const auto fim = linha + folha.width();
        const auto primeira = std::find_if(linha, fim, [](uchar cor) { return cor < 128; });
        if (primeira != fim) {
            ++linhas;
            esquerda = std::min(esquerda, int(primeira - linha));
            int x = folha.width();
            while (x && linha[x - 1] >= 128)
                --x;
            direita = std::max(direita, x);
        }
    }
    const double modulo = double(direita - esquerda) / n;
    const double esperado = std::min(0.33, largura / (n + 20)) * dpmm;
    qInfo() << largura << "mm," << n << "módulos de" << modulo / dpmm << "mm, altura" << double(linhas) / dpmm;
    return std::abs(modulo - esperado) * n <= 1.1 && std::abs(linhas - alturaBarras * dpmm) <= 1
        && std::min(esquerda, folha.width() - direita) + 1 >= 10 * modulo;
}

int main(int argc, char **argv)
{
    QGuiApplication app(argc, argv);
    bool coube = true;
    for (int n : {233, 211, 95, 475}) {
        coube &= conferirBarras(38.1, 21.2, 5, n);
        coube &= conferirBarras(63.5, 25.4, 6.6, n);
        coube &= conferirBarras(63.5, 38.1, 11, n);
    }
    const QJsonObject modelo{{"colunas", 3}, {"linhas", 7}, {"largura", 63.5}, {"altura", 38.1}};
    const QJsonObject pedido{{"modelo", modelo}, {"inicio", 21},
                             {"etiquetas", QJsonArray{QJsonObject{{"nome", "Teste A"}, {"preco", "R$ 1,00"}},
                                                      QJsonObject{{"nome", "Teste B"}, {"preco", "R$ 2,00"}}}}};
    QBuffer destino;
    RecusaNoFim motor;
    Folha ultima(&destino);
    ultima.motor = &motor;
    auto umaFolha = pedido;
    umaFolha["inicio"] = 1;
    const bool aceita = desenharFolhas(ultima, ultima.resolution(), umaFolha);
    if (!motor.terminou)
        return 3;
    if (aceita)
        qCritical() << "Falha ao encerrar a última folha ignorada";
    for (bool recusar : {false, true}) {
        QBuffer memoria;
        if (!memoria.open(QIODevice::WriteOnly))
            return 1;
        Folha folha(&memoria);
        folha.recusar = recusar;
        const bool ok = desenharFolhas(folha, folha.resolution(), pedido);
        if (folha.trocas != 1 || ok == recusar) {
            qCritical() << "Recusou a segunda folha" << recusar << "trocas" << folha.trocas << "sucesso" << ok;
            return 2;
        }
    }
    return aceita ? 4 : coube ? 0 : 5;
}
