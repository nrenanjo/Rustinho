// T024 (016, D17, D18, D31): o "Print" do código de recuperação: a gravação do cartão no destino escolhido e a marca
// anti-captura do Windows. A ponte só chega aqui depois do diálogo nativo de salvar (nada é gerado antes da escolha) e
// dos avisos do destino (D31, na ponte).
#include "rustinho/cpp/print.h"
#include "rustinho/cpp/cartao.h"

#include <QtCore/QBuffer>
#include <QtCore/QByteArray>
#include <QtCore/QCoreApplication>
#include <QtCore/QDir>
#include <QtCore/QProcess>
#include <QtCore/QFile>
#include <QtCore/QFileDevice>
#include <QtCore/QFileInfo>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QJsonValue>
#include <QtCore/QSaveFile>
#include <QtCore/QThread>
#include <QtCore/QUuid>
#include <QtCore/QtGlobal>
#include <QtGui/QGuiApplication>
#include <QtGui/QImage>
#include <QtGui/QWindow>

#include <cstdio>
#include <cerrno>
#include <cstdlib>
#include <fcntl.h>

#ifdef Q_OS_WIN
#include <windows.h>
#include <io.h>
#include <tlhelp32.h>
#ifndef WDA_EXCLUDEFROMCAPTURE
#define WDA_EXCLUDEFROMCAPTURE 0x00000011
#endif
#else
#include <climits>
#include <linux/fs.h>
#include <linux/stat.h>
#include <sys/syscall.h>
#include <csignal>
#include <sys/stat.h>
#include <unistd.h>
#endif

struct EntregaDoCartao {
    QProcess& filho;
};

bool rustinho_entregar_e_esperar(const EntregaDoCartao& entrega)
{
    QProcess& filho = entrega.filho;
    if (filho.write("!", 1) != 1)
        return false;
    filho.closeWriteChannel();
    if (filho.state() != QProcess::NotRunning && !filho.waitForFinished(-1))
        return false;
    return filho.exitStatus() == QProcess::NormalExit && filho.exitCode() == PRINT_GRAVOU;
}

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

bool autorizado();

#ifdef RUSTINHO_BUILD_DE_TESTE
bool pausarTroca(const char* variavel)
{
    const QString sinais = qEnvironmentVariable(variavel);
    if (sinais.isEmpty())
        return true;
    QFile marca(sinais + QStringLiteral("/conferido"));
    if (!marca.open(QIODevice::NewOnly | QIODevice::WriteOnly))
        return false;
    marca.close();
    int tentativas = 1500;
    while (!QFile::exists(sinais + QStringLiteral("/siga"))) {
        if (--tentativas == 0)
            return false;
        QThread::msleep(20);
    }
    return true;
}
#endif

// O gravador pode sobreviver à janela. Manter a pasta segura também nele
// e conferir o mesmo nome até a última troca, mesmo depois do segundo sinal.
class DestinoDoCartao
{
    Q_DISABLE_COPY(DestinoDoCartao)
public:
    explicit DestinoDoCartao(const QString& nome) : caminho(nome) {}
    ~DestinoDoCartao()
    {
#ifdef Q_OS_WIN
        if (pasta != INVALID_HANDLE_VALUE)
            CloseHandle(pasta);
#else
        if (imagemAberta >= 0)
            ::close(imagemAberta);
#endif
    }

    bool segurar()
    {
        const QString diretorio = QFileInfo(caminho).path();
#ifdef Q_OS_WIN
        const auto local = QDir::toNativeSeparators(diretorio).toStdWString();
        pasta = CreateFileW(local.c_str(), FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE,
                            nullptr, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, nullptr);
        if (pasta == INVALID_HANDLE_VALUE)
            return false;
#else
        numero = QFile::encodeName(diretorio);
        pasta = ondeEsta(numero);
        bool ok = false;
        pastaAberta = numero.mid(numero.lastIndexOf('/') + 1).toInt(&ok);
        if (!ok || pastaAberta < 3 || pasta.isEmpty())
            return false;
#endif
        return identificar(caminho, original);
    }

    bool mesmaPasta() const
    {
#ifndef Q_OS_WIN
        struct stat aberta{}, local{};
        return ondeEsta(numero) == pasta &&
               !::stat(numero.constData(), &aberta) && !::stat(pasta.constData(), &local) &&
               aberta.st_dev == local.st_dev && aberta.st_ino == local.st_ino;
#else
        // O próprio gravador mantém a pasta aberta sem FILE_SHARE_DELETE.
        return pasta != INVALID_HANDLE_VALUE;
#endif
    }

    bool continua() const
    {
        return mesmaPasta() && corresponde(caminho, original);
    }

    bool preparar(QSaveFile& arquivo, const QString& pronto)
    {
        // Terminar a escrita demorada antes da autorização, sem expor
        // o nome escolhido. A desistência continua válida até o segundo sinal.
        if (!continua() || !noLugarConferido(arquivo, pronto))
            return false;
#ifdef Q_OS_WIN
        return arquivo.commit() && identificar(pronto, imagem) && imagem.existe;
#else
        // Segurar o arquivo escrito para não confundir a sua identidade com
        // uma cópia que receba o mesmo nome durante a gravação.
        imagemAberta = ::fcntl(arquivo.handle(), F_DUPFD_CLOEXEC, 3);
        struct stat dados{};
        if (imagemAberta < 0 || ::fstat(imagemAberta, &dados) || !arquivo.commit())
            return false;
        imagem = {true, quint64(dados.st_dev), quint64(dados.st_ino)};
        precisaConferir = !corresponde(pronto, imagem);
        return !precisaConferir;
#endif
    }

    void cancelar(const QString& pronto)
    {
        // Se não foi possível desfazer uma troca concorrente, o nome
        // auxiliar pode ter passado a conter um arquivo de outra pessoa.
        if (imagem.existe && (!corresponde(pronto, imagem) || !QFile::remove(pronto)))
            precisaConferir = true;
    }

    bool precisaConferir = false;

    bool publicar(const QString& pronto)
    {
        // Nunca entregar ao QSaveFile o nome escolhido: ele segue um atalho
        // no instante da abertura, inclusive para outro nome na mesma pasta.
        // A troca nativa, na mesma pasta, não segue o último componente.
        if (!continua() || !corresponde(pronto, imagem))
            return false;
#ifdef RUSTINHO_BUILD_DE_TESTE
        if (!pausarTroca("RUSTINHO_TESTE_PRINT_TROCA"))
            return false;
#endif
#ifdef Q_OS_WIN
        const auto novo = QDir::toNativeSeparators(pronto).toStdWString();
        const auto final = QDir::toNativeSeparators(caminho).toStdWString();
        if (!original.existe)
            return MoveFileExW(novo.c_str(), final.c_str(), MOVEFILE_WRITE_THROUGH);
        const auto reserva = pronto + QStringLiteral(".anterior");
        const auto anterior = QDir::toNativeSeparators(reserva).toStdWString();
        if (!ReplaceFileW(final.c_str(), novo.c_str(), anterior.c_str(), 0, nullptr, nullptr))
            return false;
        if (corresponde(reserva, original)) {
            precisaConferir = !QFile::remove(reserva);
            return !precisaConferir;
        }
        precisaConferir = !corresponde(caminho, imagem) ||
                          !ReplaceFileW(final.c_str(), anterior.c_str(), nullptr, 0, nullptr, nullptr);
        return false;
#else
        // Sem arquivo, a própria operação exige o nome livre. Com arquivo,
        // a troca atômica guarda o que estava lá exatamente naquele instante.
        // Só retirar o que era de fato o arquivo selecionado. Se mudou entre
        // a conferência e a troca, devolver o arquivo concorrente com a troca
        // inversa. Nunca recorrer a um rename destrutivo sem essa garantia.
        const QByteArray novo = QFile::encodeName(QFileInfo(pronto).fileName());
        const QByteArray final = QFile::encodeName(QFileInfo(caminho).fileName());
#ifdef RUSTINHO_BUILD_DE_TESTE
        int tentativas = 0;
#endif
        const auto trocar = [&](unsigned int modo, bool desfazer = false) {
#ifdef RUSTINHO_BUILD_DE_TESTE
            if (!desfazer && !pausarTroca("RUSTINHO_TESTE_PRINT_ULTIMA"))
                return false;
            if (desfazer && qEnvironmentVariableIsSet("RUSTINHO_TESTE_PRINT_REVERSAO") &&
                (++tentativas == 1 || qEnvironmentVariableIsSet("RUSTINHO_TESTE_REVERSAO_PERSISTENTE"))) {
                std::fputs("teste: reversão interrompida\n", stderr);
                errno = EINTR;
                return false;
            }
#endif
            // Abrir o endereço escolhido e usar UMA pasta para os dois nomes.
            // Uma cópia completa, até com o mesmo nome de temporário, não
            // pode mandar um arquivo para a outra pasta. Voltar sempre pela
            // pasta original, mesmo se o nome dela mudar durante a operação.
            int diretorio = pastaAberta;
            if (!desfazer) {
                diretorio = ::open(pasta.constData(), O_PATH | O_DIRECTORY | O_CLOEXEC | O_NOFOLLOW);
                if (diretorio < 0)
                    return false;
                struct stat antes{}, agora{};
                const bool mesma = !::fstat(pastaAberta, &antes) && !::fstat(diretorio, &agora) &&
                                   antes.st_dev == agora.st_dev && antes.st_ino == agora.st_ino;
                if (!mesma || !continua() || !corresponde(pronto, imagem)) {
                    struct stat copia{};
                    if (!mesma && !::fstatat(diretorio, novo.constData(), &copia, AT_SYMLINK_NOFOLLOW))
                        precisaConferir = true;
                    ::close(diretorio);
                    return false;
                }
            }
            const auto& de = desfazer ? final : novo;
            const auto& para = desfazer ? novo : final;
            const auto rc = ::syscall(SYS_renameat2, diretorio, de.constData(), diretorio, para.constData(), modo);
            if (!desfazer)
                ::close(diretorio);
#ifdef RUSTINHO_BUILD_DE_TESTE
            if (!desfazer && rc == 0) {
                std::fputs("teste: troca realizada\n", stderr);
                pausarTroca("RUSTINHO_TESTE_PRINT_REVERSAO");
            }
#endif
            return rc == 0;
        };
        // renameat2 não oferece uma condição atômica sobre o endereço de
        // toda a árvore. Uma mudança depois da resolução do nome ainda
        // pode exigir desfazer a troca. Nunca ocultar uma falha nessa etapa.
        const auto reverter = [&](unsigned int modo) {
            for (int i = 0; i < 3 && corresponde(caminho, imagem); ++i) {
                if (trocar(modo, true))
                    return;
                if (errno != EINTR)
                    break;
            }
            precisaConferir = true;
        };
        if (!mesmaPasta())
            return false;
        if (!original.existe) {
            if (!trocar(RENAME_NOREPLACE))
                return false;
            if (mesmaPasta() && corresponde(caminho, imagem))
                return true;
            reverter(RENAME_NOREPLACE);
            return false;
        }
        if (!trocar(RENAME_EXCHANGE))
            return false;
        if (mesmaPasta() && corresponde(caminho, imagem) && corresponde(pronto, original)) {
            precisaConferir = !QFile::remove(pronto);
            return !precisaConferir;
        }
        reverter(RENAME_EXCHANGE);
        return false;
#endif
    }

private:
    const QString caminho;
#ifdef Q_OS_WIN
    HANDLE pasta = INVALID_HANDLE_VALUE;
#else
    QByteArray numero, pasta;
    int pastaAberta = -1;
    int imagemAberta = -1;
#endif
    struct Identidade {
        bool existe = false;
        quint64 volume = 0;
        quint64 arquivo = 0;
    } original, imagem;

    static bool corresponde(const QString& nome, const Identidade& esperada)
    {
        Identidade atual;
        return identificar(nome, atual) && atual.existe == esperada.existe &&
               atual.volume == esperada.volume && atual.arquivo == esperada.arquivo;
    }

    static bool identificar(const QString& caminho, Identidade& id)
    {
#ifdef Q_OS_WIN
        const auto local = QDir::toNativeSeparators(caminho).toStdWString();
        const HANDLE nome = CreateFileW(local.c_str(), FILE_READ_ATTRIBUTES,
                                       FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, nullptr,
                                       OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT, nullptr);
        if (nome == INVALID_HANDLE_VALUE)
            return GetLastError() == ERROR_FILE_NOT_FOUND;
        BY_HANDLE_FILE_INFORMATION dados{};
        const bool regular = GetFileInformationByHandle(nome, &dados) &&
                             !(dados.dwFileAttributes & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DIRECTORY));
        CloseHandle(nome);
        if (!regular)
            return false;
        id = {true, dados.dwVolumeSerialNumber, (quint64(dados.nFileIndexHigh) << 32) | dados.nFileIndexLow};
#else
        struct stat dados{};
        if (::lstat(QFile::encodeName(caminho).constData(), &dados))
            return errno == ENOENT;
        if (!S_ISREG(dados.st_mode))
            return false;
        id = {true, quint64(dados.st_dev), quint64(dados.st_ino)};
#endif
        return true;
    }
};

int gravar(const QString& caminho, const QByteArray& png, bool cartao = false)
{
    if (caminho.isEmpty())
        return PRINT_NAO_GRAVOU;
    DestinoDoCartao destino(caminho);
    if (cartao && (!destino.segurar() || !autorizado() || !destino.continua()))
        return PRINT_NAO_GRAVOU;
    const QString pronto = cartao ? QFileInfo(caminho).path() + QStringLiteral("/.") +
                                      QUuid::createUuid().toString(QUuid::Id128) + QStringLiteral(".part")
                                  : caminho;
    if (cartao && (QFileInfo(pronto).exists() || QFileInfo(pronto).isSymLink()))
        return PRINT_NAO_GRAVOU;
    // QSaveFile escreve num irmão na mesma pasta e só troca pelo nome final no commit; sem a escrita direta
    // (setDirectWriteFallback fica desligado), um arquivo antigo de mesmo nome nunca é aberto para escrita.
    QSaveFile arquivo(pronto);
    if (!arquivo.open(QIODevice::WriteOnly))
        return PRINT_NAO_GRAVOU;
    if (!noLugarConferido(arquivo, pronto)) {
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
    qint64 escritos = 0;
#ifdef RUSTINHO_BUILD_DE_TESTE
    if (!cartao && qEnvironmentVariable("RUSTINHO_TESTE_JANELA_CARTAO") == QStringLiteral("escrita")) {
        escritos = arquivo.write(png.constData(), png.size() / 2);
        if (escritos <= 0 || !arquivo.flush())
            return PRINT_NAO_GRAVOU;
        std::fputs("teste: pausa escrita\n", stderr);
        std::fflush(stderr);
        const QString trava = qEnvironmentVariable("RUSTINHO_TESTE_PRINT_TRAVA");
        for (int i = 0; i < 1000 && !QFile::exists(trava); ++i)
            QThread::msleep(20);
    }
#endif
    if (arquivo.write(png.constData() + escritos, png.size() - escritos) != png.size() - escritos ||
        (cartao && !arquivo.flush())) {
        arquivo.cancelWriting();
        return PRINT_NAO_GRAVOU;
    }
#ifdef RUSTINHO_BUILD_DE_TESTE
    if (qEnvironmentVariable("RUSTINHO_TESTE_PRINT_FALHA") == QLatin1String("depois")) {
        QObject::connect(&arquivo, &QObject::destroyed, [] {
            std::fputs("teste: arquivo destruido\n", stderr);
            std::fflush(stderr);
        });
        std::fputs("teste: depois da escrita\n", stderr);
        std::fflush(stderr);
        const QString trava = qEnvironmentVariable("RUSTINHO_TESTE_PRINT_TRAVA");
        if (trava.isEmpty()) {
            QThread::msleep(8000);
        } else {
            std::fputs("teste: gravador bloqueado\n", stderr);
            std::fflush(stderr);
            while (!QFile::exists(trava))
                QThread::msleep(20);
        }
    }
#endif
    if (!cartao)
        return arquivo.commit() ? PRINT_GRAVOU : PRINT_NAO_GRAVOU;
    if (!destino.preparar(arquivo, pronto))
        return destino.precisaConferir ? PRINT_CONFERIR : PRINT_NAO_GRAVOU;
    if (!autorizado()) {
        destino.cancelar(pronto);
        return destino.precisaConferir ? PRINT_CONFERIR : PRINT_NAO_GRAVOU;
    }
#ifdef RUSTINHO_BUILD_DE_TESTE
    // F6: o disco se prende no instante da publicação, depois da autorização final.
    const bool testarPublicacao = qEnvironmentVariable("RUSTINHO_TESTE_PRINT_FALHA") == QLatin1String("publicando");
    if (testarPublicacao) {
        std::fputs("teste: publicando\n", stderr);
        std::fflush(stderr);
        const QString trava = qEnvironmentVariable("RUSTINHO_TESTE_PRINT_TRAVA");
        while (!trava.isEmpty() && !QFile::exists(trava))
            QThread::msleep(20);
    }
#endif
    const bool gravou = destino.publicar(pronto);
    if (!gravou)
        destino.cancelar(pronto);
    if (destino.precisaConferir)
        return PRINT_CONFERIR;
#ifdef RUSTINHO_BUILD_DE_TESTE
    if (testarPublicacao) {
        std::fputs(gravou ? "teste: publicou\n" : "teste: nao publicou\n", stderr);
        std::fflush(stderr);
    }
#endif
    return gravou ? PRINT_GRAVOU : PRINT_NAO_GRAVOU;
}

// O outro processo só é o gravador de uma instância deste mesmo Rustinho.
// Mesmo com o argumento interno, a chamada direta não abre nenhum arquivo.
bool canalDoRustinho()
{
#ifdef Q_OS_WIN
    if (GetFileType(GetStdHandle(STD_INPUT_HANDLE)) != FILE_TYPE_PIPE ||
        GetFileType(GetStdHandle(STD_OUTPUT_HANDLE)) != FILE_TYPE_PIPE)
        return false;
    const HANDLE processos = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if (processos == INVALID_HANDLE_VALUE)
        return false;
    PROCESSENTRY32W entrada{};
    entrada.dwSize = sizeof entrada;
    DWORD pai = 0;
    for (BOOL ok = Process32FirstW(processos, &entrada); ok; ok = Process32NextW(processos, &entrada)) {
        if (entrada.th32ProcessID == GetCurrentProcessId()) {
            pai = entrada.th32ParentProcessID;
            break;
        }
    }
    CloseHandle(processos);
    const HANDLE processo = pai ? OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pai) : nullptr;
    if (!processo)
        return false;
    wchar_t imagem[32768], aqui[32768];
    DWORD n = 32768;
    const bool igual = QueryFullProcessImageNameW(processo, 0, imagem, &n) &&
                       GetModuleFileNameW(nullptr, aqui, 32768) == n &&
                       CompareStringOrdinal(imagem, n, aqui, n, TRUE) == CSTR_EQUAL;
    CloseHandle(processo);
    return igual;
#else
    struct stat entrada{}, saida{}, pai{}, aqui{};
    const auto nome = QByteArray("/proc/") + QByteArray::number(::getppid()) + "/exe";
    return !::fstat(STDIN_FILENO, &entrada) && S_ISFIFO(entrada.st_mode)
        && !::fstat(STDOUT_FILENO, &saida) && S_ISFIFO(saida.st_mode)
        && !::stat(nome.constData(), &pai) && !::stat("/proc/self/exe", &aqui)
        && pai.st_dev == aqui.st_dev && pai.st_ino == aqui.st_ino;
#endif
}

// Canal privado. Sem resposta, o QSaveFile desiste do temporário ao sair.
bool autorizado()
{
    return std::putchar('?') != EOF && std::fflush(stdout) == 0 && std::getchar() == '!';
}

// O gravador só recebe a pasta conferida e os dados da imagem pelo canal privado.
// Nem o nome escolhido nem a imagem passam por argumentos ou arquivos auxiliares.
int gravarIsolado(const QString& caminho, const QByteArray& png, PedidoCartao& pedido)
{
    if (caminho.isEmpty())
        return PRINT_NAO_GRAVOU;
    QProcess filho;
#ifdef RUSTINHO_BUILD_DE_TESTE
    filho.setProcessChannelMode(QProcess::ForwardedErrorChannel);
#endif
#ifdef Q_OS_WIN
    const QString programa = QCoreApplication::applicationFilePath();
#else
    // Lugar::para_gravar mantém uma pasta aberta. Só o filho herda esse descritor.
    bool ok = false;
    const int pasta = caminho.section(QLatin1Char('/'), 4, 4).toInt(&ok);
    if (!ok || pasta < 3 || !caminho.startsWith(QStringLiteral("/proc/self/fd/")))
        return PRINT_NAO_GRAVOU;
    filho.setChildProcessModifier([pasta] {
        if (::fcntl(pasta, F_SETFD, 0) < 0)
            ::_exit(PRINT_NAO_GRAVOU);
    });
    const QString programa = QStringLiteral("/proc/self/exe");
#endif
    filho.start(programa, {QStringLiteral("--receber-png-do-cartao")});
    const QByteArray nome = caminho.toUtf8();
    const quint32 tamanhos[] = {quint32(nome.size()), quint32(png.size())};
    if (!filho.waitForStarted() ||
        filho.write(reinterpret_cast<const char*>(tamanhos), sizeof tamanhos) != qint64(sizeof tamanhos) ||
        filho.write(nome) != nome.size() || filho.write(png) != png.size())
        return PRINT_NAO_GRAVOU;

    // A segunda decisão engloba a entrega, inclusive a resposta do disco.
    for (int sinal = 0; sinal < 2; ++sinal) {
        while (filho.bytesToWrite() > 0) {
            if (!filho.waitForBytesWritten(-1))
                return PRINT_NAO_GRAVOU;
        }
        if ((!filho.bytesAvailable() && !filho.waitForReadyRead(-1)) || filho.read(1) != "?")
            break;
        if (sinal == 1) {
            if (rustinho_publicar_cartao(pedido, EntregaDoCartao{filho}))
                return PRINT_GRAVOU;
            break;
        }
        if (!rustinho_liberar_cartao(pedido) || filho.write("!", 1) != 1)
            break;
    }
    filho.closeWriteChannel();
    if (filho.state() != QProcess::NotRunning && !filho.waitForFinished(-1))
        return PRINT_NAO_GRAVOU;
    if (filho.exitStatus() == QProcess::NormalExit && filho.exitCode() == PRINT_CONFERIR)
        return PRINT_CONFERIR;
    return PRINT_NAO_GRAVOU;
}

} // namespace

#ifdef Q_OS_WIN
bool rustinho_mesmo_arquivo(std::size_t antes, std::size_t agora)
{
    BY_HANDLE_FILE_INFORMATION a{}, b{};
    return GetFileInformationByHandle(reinterpret_cast<HANDLE>(antes), &a) &&
           GetFileInformationByHandle(reinterpret_cast<HANDLE>(agora), &b) &&
           a.dwVolumeSerialNumber == b.dwVolumeSerialNumber && a.nFileIndexHigh == b.nFileIndexHigh &&
           a.nFileIndexLow == b.nFileIndexLow;
}
#else
bool rustinho_pdf_inalterado(std::int32_t fd, std::uint64_t tamanho, std::int64_t segundos, std::int64_t nanos,
                             std::int64_t mudanca, std::int64_t mudancaNanos)
{
    // A confirmação da janela não pode esperar a sincronização de um disco
    // remoto. Consultar os metadados locais do próprio descritor.
    struct statx dados{};
    // Repor a data de modificação não repõe a hora da mudança no sistema.
    constexpr unsigned int campos = STATX_SIZE | STATX_MTIME | STATX_CTIME;
    return ::syscall(SYS_statx, fd, "", AT_EMPTY_PATH | AT_STATX_DONT_SYNC, campos, &dados) == 0 &&
           (dados.stx_mask & campos) == campos && dados.stx_size == tamanho &&
           dados.stx_mtime.tv_sec == segundos && dados.stx_mtime.tv_nsec == nanos &&
           dados.stx_ctime.tv_sec == mudanca && dados.stx_ctime.tv_nsec == mudancaNanos;
}
#endif

bool rustinho_aceitar_pdf()
{
    return canalDoRustinho();
}

int rustinho_receber_png()
{
    if (!canalDoRustinho())
        return PRINT_NAO_GRAVOU;
#ifdef Q_OS_WIN
    if (_setmode(_fileno(stdin), _O_BINARY) == -1)
        return PRINT_NAO_GRAVOU;
#else
    // O processo da janela pode já ter fechado. Ainda precisamos desfazer o temporário.
    std::signal(SIGPIPE, SIG_IGN);
#endif
    quint32 tamanhos[2];
    if (std::fread(tamanhos, sizeof tamanhos, 1, stdin) != 1 ||
        !tamanhos[0] || tamanhos[0] > 131072 || !tamanhos[1] || tamanhos[1] > PRINT_TETO_DO_PNG)
        return PRINT_NAO_GRAVOU;
    QByteArray nome(tamanhos[0], '\0'), png(tamanhos[1], '\0');
    int resultado = PRINT_NAO_GRAVOU;
    if (std::fread(nome.data(), tamanhos[0], 1, stdin) == 1 && !nome.contains('\0') &&
        std::fread(png.data(), tamanhos[1], 1, stdin) == 1 && png.startsWith("\x89PNG\r\n\x1a\n")) {
        const QString caminho = QString::fromUtf8(nome);
        if (caminho.toUtf8() == nome && QFileInfo(caminho).isAbsolute())
            resultado = gravar(caminho, png, true);
    }
    zerar(png);
    return resultado;
}

// No vencimento ainda há uma tarefa dentro do Qt. Desmontar o aplicativo em paralelo pode derrubá-lo.
void rustinho_sair_ja(std::int32_t codigo)
{
    std::_Exit(codigo);
}

// A mesma escrita privada e atômica do cartão, sem converter o PDF em imagem.
bool rustinho_salvar_pdf(const QString& caminho, const QByteArray& pdf)
{
    return !pdf.isEmpty() && !QFileInfo::exists(caminho) && gravar(caminho, pdf) == PRINT_GRAVOU;
}

// Um PDF tem nome próprio por pedido. A operação do sistema precisa recusar
// um arquivo que apareceu depois da conferência, inclusive na última troca.
bool rustinho_nomear_pdf(const QString& temporario, const QString& destino)
{
#ifdef Q_OS_WIN
    const auto de = QDir::toNativeSeparators(temporario).toStdWString();
    const auto para = QDir::toNativeSeparators(destino).toStdWString();
    return MoveFileExW(de.c_str(), para.c_str(), MOVEFILE_WRITE_THROUGH);
#else
    const auto de = QFile::encodeName(temporario);
    const auto para = QFile::encodeName(destino);
    return ::syscall(SYS_renameat2, AT_FDCWD, de.constData(), AT_FDCWD, para.constData(), RENAME_NOREPLACE) == 0;
#endif
}

int rustinho_salvar_cartao(const QString& caminho, rust::Slice<const std::uint8_t> dados, PedidoCartao& pedido)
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
        resultado = gravarIsolado(caminho, png, pedido);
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
