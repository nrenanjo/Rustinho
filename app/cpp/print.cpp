// T024 (016, D17, D18, D31): o "Print" do código de recuperação: a gravação do cartão no destino escolhido e a marca
// anti-captura do Windows. A ponte só chega aqui depois do diálogo nativo de salvar (nada é gerado antes da escolha) e
// dos avisos do destino (D31, na ponte).
#include "rustinho/cpp/print.h"
#include "rustinho/cpp/cartao.h"

#include <QtCore/QBuffer>
#include <QtCore/QByteArray>
#include <QtCore/QDir>
#include <QtCore/QFileDevice>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QJsonValue>
#include <QtCore/QSaveFile>
#include <QtCore/QtGlobal>
#include <QtGui/QGuiApplication>
#include <QtGui/QImage>
#include <QtGui/QWindow>

#ifdef Q_OS_WIN
#include <windows.h>
#ifndef WDA_EXCLUDEFROMCAPTURE
#define WDA_EXCLUDEFROMCAPTURE 0x00000011
#endif
#endif

namespace {

DadosDoCartao lerDados(const QString& json)
{
    const QJsonObject o = QJsonDocument::fromJson(json.toUtf8()).object();
    DadosDoCartao d;
    d.codigo = o.value(QStringLiteral("codigo")).toString();
    for (const QJsonValue& linha : o.value(QStringLiteral("matriz")).toArray())
        d.matriz.append(linha.toString());
    d.loja = o.value(QStringLiteral("loja")).toString();
    d.computador = o.value(QStringLiteral("computador")).toString();
    d.geradoEm = o.value(QStringLiteral("geradoEm")).toString();
    return d;
}

// "Zerado o que dá para zerar" (D18, S-15): as cópias que este arquivo guarda (os campos, os bytes e a imagem) saem
// zeradas da memória. Não alcança as cópias que não são dele (revisão 36, m5): o texto que veio do QML (o motor do
// QML guarda as strings e as libera quando quer), nem as cópias temporárias que o Qt faz ao converter o texto (como
// o `toUtf8()` do JSON). É o limite da tecnologia; o QML apaga a sua referência no `limpar()`.
void zerar(DadosDoCartao& d)
{
    d.codigo.fill(QChar(u'0'));
    d.codigo.clear();
    for (QString& linha : d.matriz)
        linha.fill(QChar(u'0'));
    d.matriz.clear();
}

void zerar(QByteArray& bytes)
{
    bytes.fill('\0');
    bytes.clear();
}

void zerar(QImage& imagem)
{
    if (!imagem.isNull())
        imagem.fill(0);
    imagem = QImage();
}

// Só caminho local absoluto. No Windows, um caminho de rede (\\servidor\pasta) é aceito: a ponte já deu o aviso de
// rede (D31) e a pessoa escolheu "Salvar aqui mesmo assim". Fora do Windows, "//servidor/…" vem de uma URL de rede
// (`file://servidor/…`) e não é um caminho deste computador.
bool caminhoAceito(const QString& caminho)
{
    if (caminho.isEmpty())
        return false;
    const bool deRede = caminho.startsWith(QStringLiteral("//")) || caminho.startsWith(QStringLiteral("\\\\"));
#ifdef Q_OS_WIN
    if (deRede)
        return true;
#else
    if (deRede)
        return false;
#endif
    return QDir::isAbsolutePath(caminho);
}

qint64 tetoDoPng()
{
#ifdef RUSTINHO_BUILD_DE_TESTE
    // Só no build de teste: o roteiro baixa o teto para provar que um PNG grande demais não é gravado.
    bool ok = false;
    const qint64 teto = qEnvironmentVariable("RUSTINHO_TESTE_PRINT_TETO").toLongLong(&ok);
    if (ok && teto > 0)
        return teto;
#endif
    return PRINT_TETO_DO_PNG;
}

int gravar(const QString& caminho, const QByteArray& png)
{
    // QSaveFile escreve num irmão na mesma pasta e só troca pelo nome final no commit; sem a escrita direta
    // (setDirectWriteFallback fica desligado), um arquivo antigo de mesmo nome nunca é aberto para escrita.
    QSaveFile arquivo(caminho);
    if (!arquivo.open(QIODevice::WriteOnly))
        return PRINT_NAO_GRAVOU;
#ifndef Q_OS_WIN
    // 0600 no irmão, antes de escrever: o QSaveFile copia a permissão de um arquivo antigo (um PNG 0644 continuaria
    // 0644) e, num arquivo novo, usa a padrão do sistema. Assim o nome final já nasce só do dono (S2-b; N-54, M-69l).
    if (!arquivo.setPermissions(QFileDevice::ReadOwner | QFileDevice::WriteOwner)) {
        arquivo.cancelWriting();
        return PRINT_NAO_GRAVOU;
    }
#endif
#ifdef RUSTINHO_BUILD_DE_TESTE
    // Só no build de teste: a falha no meio da gravação (N-54): metade dos bytes e a desistência.
    if (qEnvironmentVariable("RUSTINHO_TESTE_PRINT_FALHA") == QLatin1String("meio")) {
        arquivo.write(png.constData(), png.size() / 2);
        arquivo.cancelWriting();
        return PRINT_NAO_GRAVOU;
    }
#endif
    if (arquivo.write(png) != png.size()) {
        arquivo.cancelWriting();
        return PRINT_NAO_GRAVOU;
    }
    return arquivo.commit() ? PRINT_GRAVOU : PRINT_NAO_GRAVOU;
}

} // namespace

int rustinho_salvar_cartao(const QString& caminho, const QString& dados)
{
    if (!caminhoAceito(caminho))
        return PRINT_CAMINHO_INVALIDO;
    DadosDoCartao d = lerDados(dados);
    QImage imagem = rustinho_desenhar_cartao(d);
    zerar(d);
    if (imagem.isNull())
        return PRINT_DESENHO_RECUSADO;
    QByteArray png;
    {
        QBuffer buffer(&png);
        const bool salvou = buffer.open(QIODevice::WriteOnly) && imagem.save(&buffer, "PNG");
        zerar(imagem);
        if (!salvou) {
            zerar(png);
            return PRINT_NAO_GRAVOU;
        }
    }
    int resultado = PRINT_GRANDE_DEMAIS;
    if (png.size() <= tetoDoPng())
        resultado = gravar(caminho, png);
    zerar(png);
    return resultado;
}

bool rustinho_excluir_da_captura(bool ligar)
{
#ifdef Q_OS_WIN
    bool ok = true;
    for (QWindow* janela : QGuiApplication::topLevelWindows()) {
        // Só as janelas que já existem no sistema (o winId() criaria uma).
        if (!janela->handle())
            continue;
        const HWND h = reinterpret_cast<HWND>(janela->winId());
        ok = SetWindowDisplayAffinity(h, ligar ? WDA_EXCLUDEFROMCAPTURE : WDA_NONE) && ok;
    }
    return ok;
#else
    Q_UNUSED(ligar);
    return false;
#endif
}
