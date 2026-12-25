// T024 (016, D17, D18, D31): o "Print" do código de recuperação: a gravação do cartão no destino escolhido e a marca
// anti-captura do Windows. A ponte só chega aqui depois do diálogo nativo de salvar (nada é gerado antes da escolha) e
// dos avisos do destino (D31, na ponte).
#include "rustinho/cpp/print.h"
#include "rustinho/cpp/cartao.h"

#include <QtCore/QBuffer>
#include <QtCore/QByteArray>
#include <QtCore/QFile>
#include <QtCore/QFileDevice>
#include <QtCore/QFileInfo>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QJsonValue>
#include <QtCore/QSaveFile>
#include <QtCore/QThread>
#include <QtCore/QtGlobal>
#include <QtGui/QGuiApplication>
#include <QtGui/QImage>
#include <QtGui/QWindow>

#ifdef Q_OS_WIN
#include <windows.h>
#ifndef WDA_EXCLUDEFROMCAPTURE
#define WDA_EXCLUDEFROMCAPTURE 0x00000011
#endif
#else
#include <climits>
#include <unistd.h>
#endif

namespace {

DadosDoCartao lerDados(rust::Slice<const std::uint8_t> json)
{
    // Sem cópia do texto: quem chama é dono dele e o apaga.
    const QByteArray texto = QByteArray::fromRawData(reinterpret_cast<const char*>(json.data()),
                                                     static_cast<qsizetype>(json.size()));
    const QJsonObject o = QJsonDocument::fromJson(texto).object();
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
// QML guarda as strings e as libera quando quer), nem as cópias temporárias que o Qt faz ao ler o JSON. É o limite da
// tecnologia; o QML apaga a sua referência no `limpar()`, e a ponte zera o texto que passou para a outra linha.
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

#ifndef Q_OS_WIN
// Para onde o sistema diz que um endereço de /proc/self/fd aponta agora. Vazio se ele não diz.
QByteArray ondeEsta(const QByteArray& numero)
{
    QByteArray lugar(PATH_MAX, '\0');
    const ssize_t tamanho = ::readlink(numero.constData(), lugar.data(), static_cast<size_t>(lugar.size()));
    lugar.truncate(tamanho > 0 && tamanho < lugar.size() ? tamanho : 0);
    return lugar;
}
#endif

// R7: o QSaveFile segue um link que tenha aparecido no nome final depois da conferência, e abriria o irmão na pasta do
// alvo. Aqui, com o irmão já aberto e nada escrito, o nome não pode ser um link e o irmão tem de estar na pasta segura
// do `caminho`. O irmão pode não ter nome ainda (o Qt só lhe dá um no fim, onde o disco permite): por isso vale a pasta
// que o sistema diz, e não o nome. No Windows, a pasta segura não troca de nome (print.rs).
bool noLugarConferido(const QSaveFile& arquivo, const QString& caminho)
{
    if (QFileInfo(caminho).isSymLink())
        return false;
#ifdef Q_OS_WIN
    Q_UNUSED(arquivo);
    return true;
#else
    const QByteArray destino = QFile::encodeName(caminho);
    const QByteArray pasta = ondeEsta(destino.left(destino.lastIndexOf('/')));
    const QByteArray irmao = ondeEsta("/proc/self/fd/" + QByteArray::number(arquivo.handle()));
    return !pasta.isEmpty() && irmao.left(irmao.lastIndexOf('/')) == (pasta == "/" ? QByteArray() : pasta);
#endif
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
    if (caminho.isEmpty())
        return PRINT_NAO_GRAVOU;
    // QSaveFile escreve num irmão na mesma pasta e só troca pelo nome final no commit; sem a escrita direta
    // (setDirectWriteFallback fica desligado), um arquivo antigo de mesmo nome nunca é aberto para escrita.
    QSaveFile arquivo(caminho);
    if (!arquivo.open(QIODevice::WriteOnly))
        return PRINT_NAO_GRAVOU;
    if (!noLugarConferido(arquivo, caminho)) {
        arquivo.cancelWriting();
        return PRINT_NAO_GRAVOU;
    }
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
#ifdef RUSTINHO_BUILD_DE_TESTE
    // Só no build de teste: o disco lento (achado 10 da revisão 32), com o irmão já aberto.
    if (const int lenta = qEnvironmentVariableIntValue("RUSTINHO_TESTE_PRINT_LENTA"); lenta > 0)
        QThread::msleep(static_cast<unsigned long>(lenta));
#endif
    if (arquivo.write(png) != png.size()) {
        arquivo.cancelWriting();
        return PRINT_NAO_GRAVOU;
    }
    return arquivo.commit() ? PRINT_GRAVOU : PRINT_NAO_GRAVOU;
}

} // namespace

int rustinho_salvar_cartao(const QString& caminho, rust::Slice<const std::uint8_t> dados)
{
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
