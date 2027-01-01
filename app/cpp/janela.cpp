#include "rustinho/cpp/janela.h"

#include <QtGui/QGuiApplication>
#include <QtGui/QKeyEvent>
#include <QtGui/QMouseEvent>
#include <QtGui/QWheelEvent>
#include <QtGui/QIcon>
#include <QtCore/QByteArray>
#include <QtCore/QDir>
#include <QtCore/QFile>
#include <QtCore/QFileInfo>
#include <QtCore/QStandardPaths>
#include <QtCore/QSysInfo>
#include <QtCore/QTextStream>
#include <QtCore/QUrl>
#if defined(Q_OS_LINUX) && !defined(Q_OS_ANDROID)
#include <QtGui/QOffscreenSurface>
#include <QtGui/QOpenGLContext>
#include <QtGui/QOpenGLFunctions>
#include <QtQuick/QQuickWindow>
#endif
#ifdef Q_OS_WIN
#include <windows.h>
#endif
#ifdef Q_OS_ANDROID
#include <QtCore/QJniObject>
#include <QtCore/qcoreapplication_platform.h>
#endif


#if defined(RUSTINHO_BUILD_DE_TESTE) && !defined(Q_OS_ANDROID) && !defined(Q_OS_IOS)
#include <QtCore/QPointer>
#include <QtCore/QVariant>
#include <QtGui/QMouseEvent>
#include <QtGui/QPointingDevice>

// O filtro só existe na compilação de teste e ainda exige as duas opções de diagnóstico.
class RegistroK2 final : public QObject {
    QString modo;
    QPointer<QObject> tela;
    QPointer<QPointingDevice> mouse;
    static QString nome(QObject *o) {
        return QString::fromLatin1(o->metaObject()->className()) + ":" + o->objectName();
    }
    void log(QString t, QVariant a = {}, QVariant b = {}) {
        if (tela)
            QMetaObject::invokeMethod(tela.data(), "eventoK2", Qt::DirectConnection,
                Q_ARG(QVariant, QVariant(t)), Q_ARG(QVariant, a), Q_ARG(QVariant, b));
    }
public:
    RegistroK2(QString m) : QObject(qApp), modo(m) {}
    bool eventFilter(QObject *o, QEvent *e) override {
        const auto t = e->type();
        if (t == QEvent::Show && o->inherits("QQuickWindow")
                && o->metaObject()->indexOfProperty("modoK2") >= 0) {
            tela = o;
            o->setProperty("modoK2", modo);
        }
        if (!tela) return false;
        if ((t == QEvent::FocusIn || t == QEvent::FocusOut) && o->inherits("QQuickItem"))
            log(t == QEvent::FocusIn ? "entra" : "sai", nome(o), int(static_cast<QFocusEvent*>(e)->reason()));
        if (t == QEvent::KeyPress && o == tela)
            log("tecla", static_cast<QKeyEvent*>(e)->key());
        if (t != QEvent::MouseMove && t != QEvent::MouseButtonPress
                && t != QEvent::MouseButtonDblClick && t != QEvent::MouseButtonRelease) return false;
        auto m = static_cast<QMouseEvent*>(e);
        if (o != tela) {
            if (o->inherits("QQuickItem")) {
                const bool dono = m->exclusiveGrabber(m->point(0)) == o;
                log(t == QEvent::MouseMove ? "recebe" : "item", QVariant::fromValue(o),
                    QVariantList{nome(o), dono, m->scenePosition().y(), int(t)});
            }
            return false;
        }
        auto d = const_cast<QPointingDevice*>(m->pointingDevice());
        if (d && mouse != d) {
            mouse = d;
            connect(d, &QPointingDevice::grabChanged, this,
                [this](QObject *g, QPointingDevice::GrabTransition tr,
                       const QPointerEvent *, const QEventPoint &p) {
                    if (g) log("captura", QVariant::fromValue(g), QVariantList{nome(g), int(tr), p.id()});
                });
        }
        log(t == QEvent::MouseMove ? "move" : t == QEvent::MouseButtonRelease ? "solta" : "aperta",
            m->position().x(), m->position().y());
        return false;
    }
};
#endif
// T121. Só a atividade da pessoa na janela renova a autorização.
// Não copiar texto, posição, cliques gerados pelo programa ou inércia da rolagem.
void rustinho_tecla_ou_mouse() noexcept;

class AtividadeNaJanela final : public QObject {
public:
    explicit AtividadeNaJanela(QObject *pai) : QObject(pai) {}
    bool eventFilter(QObject *objeto, QEvent *evento) override
    {
        if (!objeto->isWindowType() || !evento->spontaneous())
            return false;
        switch (evento->type()) {
        case QEvent::KeyPress:
        case QEvent::KeyRelease:
            if (!static_cast<QKeyEvent *>(evento)->isAutoRepeat())
                rustinho_tecla_ou_mouse();
            break;
        case QEvent::MouseMove:
        case QEvent::MouseButtonPress:
        case QEvent::MouseButtonRelease:
        case QEvent::MouseButtonDblClick:
            if (static_cast<QMouseEvent *>(evento)->source() == Qt::MouseEventNotSynthesized)
                rustinho_tecla_ou_mouse();
            break;
        case QEvent::Wheel:
            if (static_cast<QWheelEvent *>(evento)->phase() != Qt::ScrollMomentum)
                rustinho_tecla_ou_mouse();
            break;
        default:
            break;
        }
        return false;
    }
};

void rustinho_preparar_janela()
{
    qApp->installEventFilter(new AtividadeNaJanela(qApp));

#if defined(RUSTINHO_BUILD_DE_TESTE) && !defined(Q_OS_ANDROID) && !defined(Q_OS_IOS)
    const auto args = QCoreApplication::arguments();
    QString modo;
    for (const auto &arg : args)
        if (arg.startsWith("--diagnostico-lista=")) modo = arg.section('=', 1);
    if (args.contains("--textos-da-tela") && !modo.isEmpty())
        qApp->installEventFilter(new RegistroK2(modo));
#endif
    QGuiApplication::setWindowIcon(QIcon(QStringLiteral(":/qt/qml/rustinho/icone/rustinho.png")));
    QGuiApplication::setDesktopFileName(QStringLiteral("rustinho"));
}

// No Linux o Qt desenha pelo OpenGL e, se ele não abre (sem o programa da placa, placa trocada ou atualizada sem reiniciar
// o computador, acesso remoto sem OpenGL), não troca sozinho: a janela fica toda preta e nada na tela avisa. Aqui o
// OpenGL é experimentado antes. No Windows não precisa: o próprio Qt tenta a placa e, sem ela, o desenho por processador
// do Windows (qsgrhisupport.cpp, attemptReinitWithSwRastUponFail).
bool rustinho_desenhar_sem_placa()
{
#if defined(Q_OS_LINUX) && !defined(Q_OS_ANDROID)
    // Quem já pediu o processador, ou outro desenho (Vulkan), fica com ele.
    if (qgetenv("QT_QUICK_BACKEND") == "software" || QQuickWindow::graphicsApi() != QSGRendererInterface::OpenGL)
        return false;
    QOpenGLContext contexto;
    if (contexto.create()) {
        QOffscreenSurface lugar;
        lugar.setFormat(contexto.format());
        lugar.create();
        if (contexto.makeCurrent(&lugar)) {
            const bool serve = contexto.functions()->hasOpenGLFeature(QOpenGLFunctions::Shaders);
            contexto.doneCurrent();
            if (serve)
                return false;
        }
    }
    QQuickWindow::setGraphicsApi(QSGRendererInterface::Software);
    return true;
#else
    return false;
#endif
}

QString rustinho_arquivo_local(const QString& endereco)
{
    if (!endereco.startsWith(QStringLiteral("content:")))
        return endereco;
    const QString pasta = QStandardPaths::writableLocation(QStandardPaths::CacheLocation) + QStringLiteral("/importar");
    QDir().mkpath(pasta);
    QString nome = QUrl(endereco).fileName();
    if (nome.isEmpty())
        nome = QStringLiteral("arquivo");
    // O nome que o Android mostra às vezes vem com o caminho junto.
    nome = nome.section(QLatin1Char('/'), -1).section(QLatin1Char(':'), -1);
    const QString destino = pasta + QLatin1Char('/') + nome;
    QFile::remove(destino);
    QFile origem(endereco);
    if (!origem.copy(destino))
        return endereco;
    return destino;
}

// Identificador que o sistema dá a este computador (Windows: MachineGuid,
// Linux: machine-id, Android: ANDROID_ID). O núcleo guarda só uma impressão
// digital dele no banco, para saber se o banco foi copiado para outro
// computador.
QString rustinho_identidade_do_computador()
{
#ifdef Q_OS_ANDROID
    // No Android o Qt não informa nada (QSysInfo::machineUniqueId procura o
    // machine-id do Linux, que o Android não tem), e sem identidade o núcleo
    // recusava cadastrar a loja (as faixas de códigos das peças exigem saber
    // em que aparelho o banco está): o app nunca saía da tela de boas-vindas.
    // O ANDROID_ID é o identificador do Android para este app neste aparelho:
    // muda em outro aparelho ou num aparelho zerado, que é o que importa aqui.
    const QJniObject contexto = QNativeInterface::QAndroidApplication::context();
    if (!contexto.isValid())
        return QString();
    const QJniObject resolvedor = contexto.callObjectMethod("getContentResolver", "()Landroid/content/ContentResolver;");
    if (!resolvedor.isValid())
        return QString();
    const QJniObject id = QJniObject::callStaticObjectMethod(
        "android/provider/Settings$Secure", "getString",
        "(Landroid/content/ContentResolver;Ljava/lang/String;)Ljava/lang/String;", resolvedor.object(),
        QJniObject::fromString(QStringLiteral("android_id")).object<jstring>());
    const QString texto = id.isValid() ? id.toString().trimmed() : QString();
    return texto.isEmpty() ? QString() : QStringLiteral("android:") + texto;
#else
    return QString::fromUtf8(QSysInfo::machineUniqueId());
#endif
}

// Preferência de acessibilidade "movimento reduzido" do sistema operacional (P6 / MG-8).
// Em testes automatizados pode ser controlada por `RUSTINHO_MOVIMENTO_REDUZIDO_SISTEMA=1|0`.
bool rustinho_movimento_reduzido_sistema()
{
    const QByteArray env = qgetenv("RUSTINHO_MOVIMENTO_REDUZIDO_SISTEMA").trimmed();
    if (env == "1" || env.compare("true", Qt::CaseInsensitive) == 0)
        return true;
    if (env == "0" || env.compare("false", Qt::CaseInsensitive) == 0)
        return false;
#ifdef Q_OS_ANDROID
    const QJniObject contexto = QNativeInterface::QAndroidApplication::context();
    if (!contexto.isValid())
        return false;
    const QJniObject resolvedor = contexto.callObjectMethod("getContentResolver", "()Landroid/content/ContentResolver;");
    if (!resolvedor.isValid())
        return false;
    const jfloat escala = QJniObject::callStaticMethod<jfloat>(
        "android/provider/Settings$Global", "getFloat",
        "(Landroid/content/ContentResolver;Ljava/lang/String;F)F", resolvedor.object(),
        QJniObject::fromString(QStringLiteral("animator_duration_scale")).object<jstring>(),
        1.0f);
    return escala <= 0.0f;
#elif defined(Q_OS_WIN)
    BOOL animacoes = TRUE;
    if (SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &animacoes, 0))
        return animacoes == FALSE;
    return false;
#else
    // Linux/BSD: lê arquivos de preferência KDE (`kdeglobals`) ou GTK (`gtk-3.0/settings.ini`) sem bloquear.
    const QString configDir = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation);
    if (!configDir.isEmpty()) {
        QFile kde(configDir + QStringLiteral("/kdeglobals"));
        if (kde.open(QIODevice::ReadOnly | QIODevice::Text)) {
            QTextStream in(&kde);
            while (!in.atEnd()) {
                const QString ln = in.readLine().trimmed();
                if (ln.startsWith(QStringLiteral("AnimationDurationFactor="))) {
                    const QString val = ln.mid(24).trimmed();
                    bool ok = false;
                    const double fator = val.toDouble(&ok);
                    if (ok && fator <= 0.0)
                        return true;
                }
            }
        }
        QFile gtk(configDir + QStringLiteral("/gtk-3.0/settings.ini"));
        if (gtk.open(QIODevice::ReadOnly | QIODevice::Text)) {
            QTextStream in(&gtk);
            while (!in.atEnd()) {
                const QString ln = in.readLine().trimmed();
                if (ln.startsWith(QStringLiteral("gtk-enable-animations"))) {
                    const QString val = ln.section(QLatin1Char('='), 1).trimmed().toLower();
                    if (val == QStringLiteral("0") || val == QStringLiteral("false"))
                        return true;
                }
            }
        }
    }
    return false;
#endif
}
