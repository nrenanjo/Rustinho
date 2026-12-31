// T023 (016): o modo de teste do cartão do código de recuperação. SÓ no build de teste (`--features build-de-teste`;
// o build.rs só compila este arquivo com a feature e, junto, define RUSTINHO_BUILD_DE_TESTE). O programa da loja não
// tem este código: nada grava o plano, e o argumento `--teste-cartao-codigo` não existe nele.
//
// Lê os dados de um JSON ({codigo, matriz, loja, computador, geradoEm}), desenha o cartão e grava o PNG e o plano do
// desenho (cada peça, o retângulo, a linha de base e a cor) para o roteiro `app/testes/telas_t023_cartao.py` conferir,
// sem OCR. Saídas: 0 desenhou e gravou; 3 não abriu a entrada; 4 o desenhista recusou (nada é gravado); 5 não gravou.
#ifndef RUSTINHO_BUILD_DE_TESTE
#error "cartao_teste.cpp é só do build de teste (--features build-de-teste)"
#endif

#include "rustinho/cpp/cartao.h"

#include <atomic>
#include <cstdio>

#include <QtCore/QByteArray>
#include <QtCore/QCoreApplication>
#include <QtCore/QFile>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QJsonValue>
#include <QtCore/QTimer>
#include <QtGui/QGuiApplication>

extern "C" int rustinho_teste_cartao(const char* entrada, const char* png, const char* plano)
{
    // Sem tela: o desenho é numa imagem.
    if (qEnvironmentVariableIsEmpty("QT_QPA_PLATFORM"))
        qputenv("QT_QPA_PLATFORM", "offscreen");
    static int argc = 1;
    static char nome[] = "rustinho";
    static char* argv[] = {nome, nullptr};
    QGuiApplication app(argc, argv);

    QFile arquivo(QString::fromUtf8(entrada));
    if (!arquivo.open(QIODevice::ReadOnly)) {
        std::fprintf(stderr, "teste do cartão: não abri a entrada\n");
        return 3;
    }
    const QJsonObject o = QJsonDocument::fromJson(arquivo.readAll()).object();
    DadosDoCartao dados;
    dados.codigo = o.value(QStringLiteral("codigo")).toString();
    for (const QJsonValue& linha : o.value(QStringLiteral("matriz")).toArray())
        dados.matriz.append(linha.toString());
    dados.loja = o.value(QStringLiteral("loja")).toString();
    dados.computador = o.value(QStringLiteral("computador")).toString();
    dados.geradoEm = o.value(QStringLiteral("geradoEm")).toString();

    PlanoDoCartao itens;
    const QImage imagem = rustinho_desenhar_cartao_com_plano(dados, &itens);
    if (imagem.isNull()) {
        std::fprintf(stderr, "teste do cartão: o desenhista recusou (fonte, código, matriz ou data)\n");
        return 4;
    }
    if (!imagem.save(QString::fromUtf8(png), "PNG")) {
        std::fprintf(stderr, "teste do cartão: não gravei o PNG\n");
        return 5;
    }

    QJsonArray lista;
    for (const ItemDoPlano& item : itens) {
        QJsonObject i;
        i.insert(QStringLiteral("id"), item.id);
        i.insert(QStringLiteral("tipo"), item.tipo);
        i.insert(QStringLiteral("texto"), item.texto);
        i.insert(QStringLiteral("fonte"), item.fonte);
        i.insert(QStringLiteral("cor"), item.cor);
        i.insert(QStringLiteral("px"), item.px);
        i.insert(QStringLiteral("base"), item.base);
        i.insert(QStringLiteral("avanco"), item.avanco);
        i.insert(QStringLiteral("x"), item.caixa.x());
        i.insert(QStringLiteral("y"), item.caixa.y());
        i.insert(QStringLiteral("l"), item.caixa.width());
        i.insert(QStringLiteral("a"), item.caixa.height());
        lista.append(i);
    }
    QJsonObject raiz;
    raiz.insert(QStringLiteral("largura"), imagem.width());
    raiz.insert(QStringLiteral("altura"), imagem.height());
    raiz.insert(QStringLiteral("itens"), lista);
    QFile saida(QString::fromUtf8(plano));
    if (!saida.open(QIODevice::WriteOnly | QIODevice::Truncate) ||
        saida.write(QJsonDocument(raiz).toJson()) < 0) {
        std::fprintf(stderr, "teste do cartão: não gravei o plano\n");
        QFile::remove(QString::fromUtf8(png)); // sem o plano, nada fica pela metade
        return 5;
    }
    return 0;
}

namespace {
std::atomic<bool> lacoAcabou{false};
} // namespace

// Fecha o programa sozinho, assim que ele deixar, e anota quando o laço da janela acabou.
extern "C" void rustinho_teste_fechar_sozinho()
{
    QObject::connect(qApp, &QCoreApplication::aboutToQuit, qApp, [] { lacoAcabou = true; });
    QTimer::singleShot(0, qApp, &QCoreApplication::quit);
}

extern "C" bool rustinho_teste_laco_acabou()
{
    return lacoAcabou;
}
