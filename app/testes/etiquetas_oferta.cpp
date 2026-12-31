// PEC-08. Exercita o desenho real das folhas em PDF, sem usar impressora.
#include "rustinho/cpp/pdf.h"
#include <QtCore/QDir>
#include <QtCore/QElapsedTimer>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QProcess>
#include <QtCore/QFile>
#include <QtCore/QTemporaryDir>
#include <QtCore/QThread>
#include <QtGui/QGuiApplication>

int main(int argc, char **argv)
{
    QGuiApplication app(argc, argv);
    int falhas = 0;
    for (int n : {65, 33, 21}) {
        const QJsonObject modelo{{"colunas", n == 65 ? 5 : 3}, {"linhas", n == 65 ? 13 : n == 33 ? 11 : 7},
                                 {"esquerda", 6}, {"topo", 10}, {"espacoH", 2.5}, {"largura", n == 65 ? 38.1 : 63.5},
                                 {"altura", n == 65 ? 21.2 : n == 33 ? 25.4 : 38.1}};
        const QJsonObject normal{{"nome", "Filtro"}, {"preco", "R$ 10,00"}, {"codigo", "P1"}, {"loja","Teste"},
                                 {"barras", "101101100101010010101"}, {"textoBarras","P1"}};
        QJsonObject oferta = normal;
        oferta["preco"] = "R$ 8,50";
        oferta["validade"] = "Até 31/12/2099";
        const QJsonObject raiz{{"modelo", modelo}, {"etiquetas", QJsonArray{normal, oferta}}};
        const QString arquivo = QDir::temp().filePath(QString("pec08-%1-%2.pdf").arg(app.applicationPid()).arg(n));
        if (!rustinho_gerar_etiquetas(QString::fromUtf8(QJsonDocument(raiz).toJson()), arquivo))
            return 2;
        QProcess ler;
        ler.start("pdftotext", {"-layout", arquivo, "-"});
        if (!ler.waitForFinished() || ler.exitCode() != 0)
            return 3;
        const QString texto = QString::fromUtf8(ler.readAllStandardOutput()).simplified();
        const bool ok = texto.count("31/12/2099") == 1 && texto.contains("8,50") && texto.contains("10,00")
                        && texto.count("P1") == 4;
        qInfo().noquote() << n << (ok ? "OK" : "FALHA") << texto;
        falhas += !ok;
        oferta["preco"] = "R$ 100.000.000,00";
        oferta["codigo"] = "cód. C0123456789AB-0001";
        for (bool barras : {false, true}) {
            const QString comprido(40, 'W');
            oferta["barras"] = barras ? normal["barras"] : QJsonValue("");
            oferta["textoBarras"] = barras ? comprido : QString();
            const QJsonObject grande{{"modelo", modelo}, {"etiquetas", QJsonArray{oferta}}};
            const QString caminho = arquivo + (barras ? "-maior.pdf" : "-maior-sem-barras.pdf");
            if (!rustinho_gerar_etiquetas(QString::fromUtf8(QJsonDocument(grande).toJson()), caminho))
                return 2;
            ler.start("pdftotext", {"-layout", caminho, "-"});
            if (!ler.waitForFinished() || ler.exitCode() != 0)
                return 3;
            const QString maior = QString::fromUtf8(ler.readAllStandardOutput()).simplified();
            const bool cabe = maior.contains("31/12/2099") && maior.contains("100.000.000,00")
                              && maior.contains("C0123456789AB-0001") && (!barras || maior.contains(comprido));
            qInfo().noquote() << n << (cabe ? "OK" : "FALHA") << maior;
            falhas += !cabe;
        }
    }
#ifdef Q_OS_LINUX
    // SER-05. Só a impressora simulada desta prova está no caminho de busca.
    QTemporaryDir fila;
    if (!fila.isValid())
        return 4;
    QFile lp(fila.filePath("lp"));
    if (!lp.open(QIODevice::WriteOnly) || lp.write("#!/bin/sh\nexec /bin/sleep 5\n") < 0)
        return 5;
    lp.close();
    if (!lp.setPermissions(QFileDevice::ReadOwner | QFileDevice::WriteOwner | QFileDevice::ExeOwner))
        return 6;
    if (!qputenv("PATH", fila.path().toUtf8()))
        return 7;
    QElapsedTimer tempo;
    tempo.start();
    const auto resposta = rustinho_enviar_pdf("%PDF-teste", 200, [](int) { return true; });
    qInfo() << "Impressora sem resposta" << resposta << tempo.elapsed() << "ms";
    if (resposta != -1 || tempo.elapsed() > 1000)
        return 8;
    // A sessão muda durante a partida. Só o lp simulado cria o sinal de início.
    if (!lp.open(QIODevice::WriteOnly | QIODevice::Truncate)
        || lp.write("#!/bin/sh\n: > \"$0.inicio\"\nexec /bin/cat > \"$0.recebido\"\n") < 0)
        return 11;
    lp.close();
    const auto inicio = lp.fileName() + ".inicio";
    const auto recebido = lp.fileName() + ".recebido";
    const QByteArray conteudo("%PDF-teste");
    tempo.restart();
    const auto cancelada = rustinho_enviar_pdf(conteudo, 2000, [&](int) {
        while (!QFile::exists(inicio) && tempo.elapsed() < 1000)
            QThread::msleep(2);
        return !QFile::exists(inicio);
    });
    qInfo() << "Troca de sessão na partida" << cancelada << "bytes" << QFile(recebido).size();
    if (!QFile::exists(inicio) || cancelada != -2 || QFile(recebido).size() != 0)
        return 12;
    if (rustinho_enviar_pdf(conteudo, 2000, [](int) { return true; }) != 1)
        return 13;
    QFile entregue(recebido);
    if (!entregue.open(QIODevice::ReadOnly) || entregue.readAll() != conteudo)
        return 14;
    // Se tentar abrir o lp com o prazo esgotado, a permissão negada vira falha comum.
    if (!lp.setPermissions(QFileDevice::ReadOwner))
        return 10;
    const auto vencido = rustinho_enviar_pdf("%PDF-teste", 0, [](int) { return true; });
    qInfo() << "Prazo vencido antes de iniciar" << vencido;
    if (vencido != -1)
        return 9;
#endif
    return falhas;
}
