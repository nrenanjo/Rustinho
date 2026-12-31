// Piloto dos testes do abismo (0.9.20, etapa 1). Não faz parte do Rustinho: o _abismo_piloto.py o compila e o carrega
// junto do programa (LD_PRELOAD), e ele aperta, arrasta e fotografa por dentro, pelo mesmo caminho dos eventos do sistema.
// Assim o dedo, a roda, o arquivo arrastado e as escalas de 125% e 150% são testados no programa de verdade, com ou sem
// tela. Lê um pedido por linha (JSON) na entrada e responde na saída, em linhas que começam com PILOTO.
#include <QtCore/QCoreApplication>
#include <QtCore/QAbstractEventDispatcher>
#include <chrono>
#include <QtCore/QElapsedTimer>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QJsonValue>
#include <QtCore/QMimeData>
#include <QtCore/QMutex>
#include <QtCore/QSet>
#include <QtCore/QTimer>
#include <QtCore/QUrl>
#include <QtGui/QBackingStore>
#include <QtGui/QGuiApplication>
#include <QtGui/QImage>
#include <QtGui/QInputMethod>
#include <QtGui/QPointingDevice>
#include <QtGui/QStyleHints>
#include <QtGui/private/qhighdpiscaling_p.h>
#include <QtGui/private/qpointingdevice_p.h>
#include <QtGui/qpa/qplatformdrag.h>
#include <QtGui/qpa/qwindowsysteminterface.h>
#include <QtQml/QQmlContext>
#include <QtQml/QQmlEngine>
#include <QtQml/QQmlExpression>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>
#include <QtGui/QScreen>
#include <QtQuick/QSGRendererInterface>
#include <QtTest/qtestmouse.h>
#include <QtTest/qtesttouch.h>

#include <dlfcn.h>

#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <functional>
#include <iostream>
#include <string>
#include <thread>
#include <vector>

// Só com RUSTINHO_ABISMO_DESENHO=simulada (veja _abismo_piloto.py): o Rustinho desenha com o OpenGL, como na placa de
// vídeo, mas feito pelo processador e sem tela nenhuma. O `eglfs` do Qt pede uma janela ao EGL; aqui ela vira uma imagem
// na memória. No resto do tempo ninguém chama estas funções, e elas só repassam o pedido.
namespace {
const char *telaSimulada()
{
    static const char *medida = std::getenv("RUSTINHO_PILOTO_TELA");
    return medida;
}
template <typename F>
F doEgl(const char *nome)
{
    static void *egl = dlopen("libEGL.so.1", RTLD_NOW);
    return reinterpret_cast<F>(dlsym(egl, nome));
}
constexpr int FIM = 0x3038, TIPO = 0x3033, NA_MEMORIA = 0x0001, LARGURA = 0x3057, ALTURA = 0x3056;
} // namespace

extern "C" __attribute__((visibility("default"))) unsigned eglChooseConfig(void *tela, const int *pedido, void **saida,
                                                                           int cabem, int *quantos)
{
    static const auto real = doEgl<unsigned (*)(void *, const int *, void **, int, int *)>("eglChooseConfig");
    std::vector<int> v;
    for (; telaSimulada() && pedido && *pedido != FIM; pedido += 2) {
        v.push_back(pedido[0]);
        v.push_back(pedido[0] == TIPO ? NA_MEMORIA : pedido[1]);
    }
    v.push_back(FIM);
    return real(tela, telaSimulada() ? v.data() : pedido, saida, cabem, quantos);
}

extern "C" __attribute__((visibility("default"))) void *eglCreateWindowSurface(void *tela, void *config,
                                                                               unsigned long janela, const int *resto)
{
    if (!telaSimulada())
        return doEgl<void *(*)(void *, void *, unsigned long, const int *)>("eglCreateWindowSurface")(tela, config, janela,
                                                                                                    resto);
    int largura = 0, altura = 0;
    std::sscanf(telaSimulada(), "%dx%d", &largura, &altura);
    const int medidas[] = { LARGURA, largura, ALTURA, altura, FIM };
    return doEgl<void *(*)(void *, void *, const int *)>("eglCreatePbufferSurface")(tela, config, medidas);
}

// Desenho por processador: o Qt desenha numa imagem e entrega à tela só os pedaços que mudaram. Guarda o que chegou à
// tela, pedaço por pedaço, e repassa a entrega.
namespace {
QImage telaDoComputador;
}
void QBackingStore::flush(const QRegion &pedaco, QWindow *janela, const QPoint &desvio)
{
    const auto *imagem = static_cast<const QImage *>(paintDevice());
    if (window()->inherits("QQuickApplicationWindow") && imagem) {
        if (telaDoComputador.size() != imagem->size() || telaDoComputador.format() != imagem->format()) {
            telaDoComputador = QImage(imagem->size(), imagem->format());
            telaDoComputador.fill(Qt::green);
        }
        const qsizetype ponto = imagem->depth() / 8;
        for (const QRect &r : QHighDpi::toNativeLocalRegion(pedaco, window()) & imagem->rect())
            for (int y = r.top(); y <= r.bottom(); ++y)
                std::memcpy(telaDoComputador.scanLine(y) + r.left() * ponto, imagem->constScanLine(y) + r.left() * ponto,
                            r.width() * ponto);
    }
    using Entrega = void (*)(QBackingStore *, const QRegion &, QWindow *, const QPoint &);
    static const auto real = reinterpret_cast<Entrega>(
            dlsym(RTLD_NEXT, "_ZN13QBackingStore5flushERK7QRegionP7QWindowRK6QPoint"));
    real(this, pedaco, janela, desvio);
}

namespace {

QString quem(const QObject *o)
{
    QString classe = QString::fromLatin1(o->metaObject()->className());
    const auto corte = classe.indexOf(QLatin1String("_QML"));
    if (corte > 0)
        classe.truncate(corte);
    return classe + QLatin1Char('@') + QString::number(reinterpret_cast<quintptr>(o), 16) + QLatin1Char('#')
            + o->objectName();
}

class Piloto : public QObject
{
public:
    QQuickWindow *janela()
    {
        if (!m_janela)
            for (QWindow *w : QGuiApplication::topLevelWindows())
                if (auto *q = qobject_cast<QQuickWindow *>(w); q && q->inherits("QQuickApplicationWindow"))
                    m_janela = q;
        return m_janela;
    }

    void pedido(const QByteArray &linha)
    {
        const QJsonObject p = QJsonDocument::fromJson(linha).object();
        QJsonObject r;
        try {
            r = fazer(p);
        } catch (const char *erro) {
            r[QStringLiteral("erro")] = QString::fromUtf8(erro);
        }
        r[QStringLiteral("n")] = p.value(QLatin1String("n"));
        const QByteArray saida = QJsonDocument(r).toJson(QJsonDocument::Compact);
        std::printf("PILOTO %s\n", saida.constData());
        std::fflush(stdout);
    }

    bool eventFilter(QObject *o, QEvent *e) override
    {
        if (!m_anotando)
            return false;
        auto *item = qobject_cast<QQuickItem *>(o);
        if (!item)
            return false;
        if (e->type() == QEvent::ContextMenu) {
            const QPointF cena = item->mapToScene(static_cast<QContextMenuEvent *>(e)->pos());
            m_recebidos.append(QJsonArray { quem(o), cena.x(), cena.y() });
        }
        if (!e->isPointerEvent())
            return false;
        const auto tipo = e->type();
        if (tipo != QEvent::MouseButtonPress && tipo != QEvent::Wheel && tipo != QEvent::TouchBegin)
            return false;
        auto *p = static_cast<QPointerEvent *>(e);
        const QPointF cena = item->mapToScene(p->point(0).position());
        m_recebidos.append(QJsonArray { quem(o), cena.x(), cena.y() });
        return false;
    }

private:
    QPointer<QQuickWindow> m_janela;
    bool m_anotando = false;
    QJsonArray m_recebidos;
    struct Quadro {
        double sincronizar = -1, desenhar = -1, desenhado = -1, troca = -1;
    };
    QList<Quadro> m_quadros;
    struct Passo {
        char sinal;
        double quando;
        double altura;
    };
    QList<Passo> m_passos;
    Quadro m_atual;
    QElapsedTimer m_relogio;
    QList<QMetaObject::Connection> m_medida;
    quint64 m_serie = 0;
    QPointingDevice *m_dedo = nullptr;
    QMimeData m_arquivo;
    Qt::MouseButtons m_botoes = Qt::NoButton;
    ulong m_hora = 1000000;
    QSet<const QPointingDevice *> m_ligados;

    void observar(const QPointingDevice *d)
    {
        if (m_ligados.contains(d))
            return;
        m_ligados.insert(d);
        connect(d, &QPointingDevice::grabChanged, this,
                [this](QObject *q, QPointingDevice::GrabTransition t, const QPointerEvent *, const QEventPoint &ponto) {
            if (m_anotando && q && (t == QPointingDevice::GrabExclusive || t == QPointingDevice::GrabPassive))
                m_recebidos.append(QJsonArray { quem(q), ponto.scenePosition().x(), ponto.scenePosition().y() });
        });
    }

    // Os eventos entram pela porta do sistema, com o lugar exato (na escala de 125% ele quase nunca é um número inteiro) e
    // a hora de cada um: `ms` é quanto tempo passou desde o anterior. É dela que o Qt tira a velocidade do dedo. O relógio
    // é um só: a lista não atende a roda que parece ter vindo antes do último toque.
    void mouse(QEvent::Type tipo, const QPointF &onde, Qt::MouseButton botao = Qt::NoButton, int ms = 1)
    {
        m_hora += ms;
        if (tipo == QEvent::MouseButtonPress)
            m_botoes |= botao;
        else if (tipo == QEvent::MouseButtonRelease)
            m_botoes &= ~botao;
        qt_handleMouseEvent(janela(), onde, janela()->mapToGlobal(onde), m_botoes, botao, tipo, Qt::NoModifier,
                            int(m_hora));
        if (tipo == QEvent::MouseButtonRelease)
            m_hora += 1000; // o próximo clique não vira clique duplo
        QCoreApplication::processEvents();
    }
    void dedo(QEventPoint::State estado, const QPointF &onde, int id = 0, int ms = 1)
    {
        m_hora += ms;
        QWindowSystemInterface::TouchPoint ponto;
        ponto.id = id;
        ponto.state = estado;
        ponto.pressure = estado == QEventPoint::State::Released ? 0 : 1;
        ponto.area.setSize(QSizeF(1, 1));
        ponto.area.moveCenter(QHighDpi::toNativeGlobalPosition(janela()->mapToGlobal(onde), janela()));
        QWindowSystemInterface::handleTouchEvent<QWindowSystemInterface::SynchronousDelivery>(
                janela(), m_hora, aparelhoDoDedo(), { ponto });
        QCoreApplication::processEvents();
    }
    void cancelarDedo()
    {
        QWindowSystemInterface::handleTouchCancelEvent<QWindowSystemInterface::SynchronousDelivery>(
                janela(), ++m_hora, aparelhoDoDedo());
        QCoreApplication::processEvents();
    }
    QPointingDevice *aparelhoDoDedo()
    {
        if (!m_dedo)
            m_dedo = QTest::createTouchDevice();
        observar(m_dedo);
        return m_dedo;
    }
    void roda(const QPointF &onde, int giro)
    {
        m_hora += 50;
        QWindowSystemInterface::handleWheelEvent(
                janela(), m_hora, QHighDpi::toNativeLocalPosition(onde, janela()),
                QHighDpi::toNativeGlobalPosition(janela()->mapToGlobal(onde), janela()), QPoint(), QPoint(0, giro));
        QCoreApplication::processEvents();
    }
    // Cancela o botão ou o dedo em quem o segurou, sem clique: a varredura aperta em tudo e não aciona nada.
    void largar(const QPointingDevice *qual)
    {
        auto *aparelho = QPointingDevicePrivate::get(const_cast<QPointingDevice *>(qual));
        QObjectList todos;
        for (const auto &ponto : std::as_const(aparelho->activePoints).values()) {
            if (ponto.exclusiveGrabber)
                todos.append(ponto.exclusiveGrabber);
            for (const auto &quem : ponto.passiveGrabbers)
                if (quem)
                    todos.append(quem);
        }
        for (QObject *quem : std::as_const(todos))
            aparelho->removeGrabber(quem, true);
    }
    // O menu do botão direito de um campo (Qt 6.9 em diante) abre numa janela só dele e fica com o teclado: sem fechá-lo,
    // nem o Esc chega ao Rustinho. Devolve onde cada um estava, na tela do computador.
    QJsonArray fecharMenus()
    {
        QCoreApplication::processEvents();
        QJsonArray achados;
        for (QWindow *w : QGuiApplication::topLevelWindows())
            if (w != janela() && w->isVisible() && w->type() == Qt::Popup) {
                achados.append(QJsonArray { w->x(), w->y(), w->width(), w->height() });
                w->close();
            }
        if (!achados.isEmpty()) {
            janela()->requestActivate();
            QCoreApplication::processEvents();
        }
        return achados;
    }
    // Espera a tela ser desenhada: o movimento do dedo só chega às telas junto do quadro seguinte.
    void esperarQuadro()
    {
        bool pronto = false;
        const auto vigia = connect(janela(), &QQuickWindow::frameSwapped, this, [&pronto] { pronto = true; });
        janela()->update();
        QElapsedTimer t;
        for (t.start(); !pronto && t.elapsed() < 1000;)
            QCoreApplication::processEvents(QEventLoop::AllEvents, 5);
        disconnect(vigia);
    }
    QJsonValue avaliar(const QString &codigo, QString *erro)
    {
        QQmlExpression e(qmlContext(janela()), janela(), codigo);
        QVariant v = e.evaluate();
        if (e.hasError())
            *erro = e.error().toString();
        if (v.canConvert<QJSValue>())
            v = v.value<QJSValue>().toVariant();
        return QJsonValue::fromVariant(v);
    }

    QJsonObject fazer(const QJsonObject &p)
    {
        const QString c = p.value(QLatin1String("c")).toString();
        QQuickWindow *w = janela();
        if (!w)
            throw "a janela ainda não existe";
        const QPointF lugar(p.value(QLatin1String("x")).toDouble(), p.value(QLatin1String("y")).toDouble());
        QJsonObject r;
        if (c == QLatin1String("js")) {
            QString erro;
            r[QStringLiteral("v")] = avaliar(p.value(QLatin1String("js")).toString(), &erro);
            if (!erro.isEmpty())
                r[QStringLiteral("erro")] = erro;
        } else if (c == QLatin1String("mouse")) {
            const QString t = p.value(QLatin1String("t")).toString();
            const QString qual = p.value(QLatin1String("b")).toString();
            const Qt::MouseButton b = qual == QLatin1String("dir") ? Qt::RightButton
                    : qual == QLatin1String("meio") ? Qt::MiddleButton : Qt::LeftButton;
            observar(QPointingDevice::primaryPointingDevice());
            if (t == QLatin1String("move")) {
                mouse(QEvent::MouseMove, lugar, Qt::NoButton, p.value(QLatin1String("ms")).toInt(1));
            } else if (t == QLatin1String("aperta")) {
                mouse(QEvent::MouseButtonPress, lugar, b);
            } else if (t == QLatin1String("solta")) {
                mouse(QEvent::MouseButtonRelease, lugar, b);
            } else if (t == QLatin1String("clique")) {
                mouse(QEvent::MouseButtonPress, lugar, b);
                mouse(QEvent::MouseButtonRelease, lugar, b, 20);
            } else {
                throw "mouse: t desconhecido";
            }
        } else if (c == QLatin1String("roda")) {
            roda(lugar, p.value(QLatin1String("d")).toInt());
        } else if (c == QLatin1String("dedo")) {
            const QString t = p.value(QLatin1String("t")).toString();
            const int id = p.value(QLatin1String("id")).toInt();
            const int ms = p.value(QLatin1String("ms")).toInt(16);
            if (t == QLatin1String("aperta")) {
                dedo(QEventPoint::State::Pressed, lugar, id);
            } else if (t == QLatin1String("move")) {
                dedo(QEventPoint::State::Updated, lugar, id, ms);
                esperarQuadro();
            } else if (t == QLatin1String("solta")) {
                dedo(QEventPoint::State::Released, lugar, id, ms);
            } else if (t == QLatin1String("toque")) {
                dedo(QEventPoint::State::Pressed, lugar, id);
                dedo(QEventPoint::State::Released, lugar, id, 40);
            } else if (t == QLatin1String("cancela")) {
                cancelarDedo();
            } else {
                throw "dedo: t desconhecido";
            }
        } else if (c == QLatin1String("gesto")) {
            // Aperta no primeiro lugar, passa por todos os outros e, com `solta`, solta no último. Entre um e outro passam
            // `ms`. Responde o valor de `js` depois do aperto e de cada passo.
            const bool comDedo = p.value(QLatin1String("com")).toString() == QLatin1String("dedo");
            const int ms = p.value(QLatin1String("ms")).toInt(16);
            const QString codigo = p.value(QLatin1String("js")).toString();
            const QJsonArray pontos = p.value(QLatin1String("pontos")).toArray();
            QJsonArray valores;
            QString erro;
            QPointF onde;
            for (qsizetype i = 0; i < pontos.size(); ++i) {
                onde = QPointF(pontos[i][0].toDouble(), pontos[i][1].toDouble());
                if (comDedo) {
                    dedo(i ? QEventPoint::State::Updated : QEventPoint::State::Pressed, onde, 0, ms);
                } else {
                    if (!i)
                        mouse(QEvent::MouseMove, onde, Qt::NoButton, ms);
                    mouse(i ? QEvent::MouseMove : QEvent::MouseButtonPress, onde, i ? Qt::NoButton : Qt::LeftButton, ms);
                }
                esperarQuadro();
                valores.append(avaliar(codigo, &erro));
            }
            if (p.value(QLatin1String("solta")).toBool()) {
                if (comDedo)
                    dedo(QEventPoint::State::Released, onde, 0, ms);
                else
                    mouse(QEvent::MouseButtonRelease, onde, Qt::LeftButton, ms);
            }
            r[QStringLiteral("v")] = valores;
            if (!erro.isEmpty())
                r[QStringLiteral("erro")] = erro;
        } else if (c == QLatin1String("varre")) {
            // Aperta em cada lugar e larga sem clique. Responde, para cada um, quem recebeu e em que lugar da tela.
            const QString com = p.value(QLatin1String("com")).toString();
            const QJsonArray pontos = p.value(QLatin1String("pontos")).toArray();
            observar(QPointingDevice::primaryPointingDevice());
            QJsonArray todos;
            for (const auto &ponto : pontos) {
                const QPointF onde(ponto[0].toDouble(), ponto[1].toDouble());
                m_recebidos = {};
                m_anotando = true;
                if (com == QLatin1String("dedo")) {
                    dedo(QEventPoint::State::Pressed, onde);
                    m_anotando = false;
                    largar(aparelhoDoDedo());
                    dedo(QEventPoint::State::Released, onde);
                } else if (com == QLatin1String("direito")) {
                    // O botão direito de verdade: do Qt 6.9 em diante, é dele que o Qt faz o pedido de menu.
                    mouse(QEvent::MouseButtonPress, onde, Qt::RightButton);
                    mouse(QEvent::MouseButtonRelease, onde, Qt::RightButton);
                    m_anotando = false;
                    if (const QJsonArray menus = fecharMenus(); !menus.isEmpty())
                        r[QStringLiteral("menus")] = menus;
                } else if (com == QLatin1String("menu")) {
                    QContextMenuEvent e(QContextMenuEvent::Mouse, onde.toPoint(), w->mapToGlobal(onde.toPoint()));
                    QCoreApplication::sendEvent(w, &e);
                    m_anotando = false;
                    if (const QJsonArray menus = fecharMenus(); !menus.isEmpty())
                        r[QStringLiteral("menus")] = menus;
                } else {
                    mouse(QEvent::MouseButtonPress, onde, Qt::LeftButton);
                    m_anotando = false;
                    largar(QPointingDevice::primaryPointingDevice());
                    mouse(QEvent::MouseButtonRelease, onde, Qt::LeftButton);
                }
                todos.append(m_recebidos);
            }
            r[QStringLiteral("v")] = todos;
        } else if (c == QLatin1String("anota")) {
            // Com `v`, começa a anotar quem recebe cada aperto, roda e menu, e em que lugar da tela; sem, para. Responde o
            // que foi anotado desde o último pedido.
            observar(QPointingDevice::primaryPointingDevice());
            if (m_dedo)
                observar(m_dedo);
            r[QStringLiteral("v")] = m_recebidos;
            m_recebidos = {};
            m_anotando = p.value(QLatin1String("v")).toBool();
        } else if (c == QLatin1String("arquivo")) {
            // Um arquivo do computador arrastado para a janela.
            m_arquivo.setUrls({ QUrl::fromLocalFile(p.value(QLatin1String("caminho")).toString()) });
            const QPoint nativo = QHighDpi::toNativeLocalPosition(lugar, w).toPoint();
            const QString t = p.value(QLatin1String("t")).toString();
            if (t == QLatin1String("move")) {
                const auto resposta = QWindowSystemInterface::handleDrag(w, &m_arquivo, nativo, Qt::CopyAction,
                                                                         Qt::LeftButton, Qt::NoModifier);
                r[QStringLiteral("v")] = resposta.isAccepted();
            } else if (t == QLatin1String("solta")) {
                const auto resposta = QWindowSystemInterface::handleDrop(w, &m_arquivo, nativo, Qt::CopyAction,
                                                                         Qt::NoButton, Qt::NoModifier);
                r[QStringLiteral("v")] = resposta.isAccepted();
            } else {
                QWindowSystemInterface::handleDrag(w, nullptr, QPoint(), Qt::IgnoreAction, Qt::NoButton,
                                                   Qt::NoModifier);
            }
        } else if (c == QLatin1String("texto")) {
            const QString texto = p.value(QLatin1String("v")).toString();
            for (const QChar letra : texto) {
                QKeyEvent desce(QEvent::KeyPress, 0, Qt::NoModifier, QString(letra));
                QKeyEvent sobe(QEvent::KeyRelease, 0, Qt::NoModifier, QString(letra));
                QCoreApplication::sendEvent(w, &desce);
                QCoreApplication::sendEvent(w, &sobe);
            }
        } else if (c == QLatin1String("tecla")) {
            const auto tecla = p.value(QLatin1String("v")).toInt();
            const auto junto = Qt::KeyboardModifiers(p.value(QLatin1String("m")).toInt());
            QWindowSystemInterface::handleKeyEvent<QWindowSystemInterface::SynchronousDelivery>(
                    w, QEvent::KeyPress, tecla, junto);
            QWindowSystemInterface::handleKeyEvent<QWindowSystemInterface::SynchronousDelivery>(
                    w, QEvent::KeyRelease, tecla, junto);
        } else if (c == QLatin1String("foto")) {
            // Por processador, o que foi mesmo para a tela do computador (veja QBackingStore::flush). O grabWindow() da
            // janela desenha tudo de novo e esconderia um pedaço que o Rustinho deixou de atualizar.
            const bool porProcessador = w->rendererInterface()->graphicsApi() == QSGRendererInterface::Software;
            const QImage foto = porProcessador ? telaDoComputador : w->grabWindow();
            r[QStringLiteral("v")] = foto.save(p.value(QLatin1String("arquivo")).toString());
            r[QStringLiteral("largura")] = foto.width();
            r[QStringLiteral("altura")] = foto.height();
        } else if (c == QLatin1String("tamanho")) {
            w->setWindowState(Qt::WindowNoState);
            w->resize(p.value(QLatin1String("x")).toInt(), p.value(QLatin1String("y")).toInt());
        } else if (c == QLatin1String("campo")) {
            const QRectF campo = QGuiApplication::inputMethod()->cursorRectangle();
            r[QStringLiteral("v")] = QJsonArray { campo.x(), campo.y(), campo.width(), campo.height() };
        } else if (c == QLatin1String("medir")) {
            // O sinal de troca inclui espera pela apresentação. Separar as
            // etapas da cena sem mudar o relógio nem a cadência da janela.
            for (const auto &ligacao : std::as_const(m_medida))
                disconnect(ligacao);
            m_medida.clear();
            quint64 serie;
            {
                QMutexLocker trava(&m_travaDosQuadros);
                serie = ++m_serie;
                m_quadros.clear();
                m_passos.clear();
                m_atual = {};
                m_relogio.start();
            }
            // Só no diagnóstico. Observar os sinais sem produzir quadros, rodar
            // JavaScript, imprimir ou acordar a interface por conta própria.
            if (qEnvironmentVariableIsSet("RUSTINHO_ABISMO_ETAPAS")) {
                using Relogio = std::chrono::steady_clock;
                const auto inicio = Relogio::now() - std::chrono::nanoseconds(m_relogio.nsecsElapsed());
                const auto passo = [this, serie, inicio](char sinal, qreal altura = -1) {
                    const double quando = std::chrono::duration<double, std::milli>(Relogio::now() - inicio).count();
                    QMutexLocker trava(&m_travaDosQuadros);
                    if (serie == m_serie)
                        m_passos.append(Passo{sinal, quando, altura});
                };
                const auto observar = [this, passo](auto *origem, auto sinal, char sigla) {
                    m_medida.append(connect(origem, sinal, this, [passo, sigla] { passo(sigla); }, Qt::DirectConnection));
                };
                observar(QAbstractEventDispatcher::instance(), &QAbstractEventDispatcher::awake, 'A');
                observar(QAbstractEventDispatcher::instance(), &QAbstractEventDispatcher::aboutToBlock, 'B');
                observar(w, &QQuickWindow::afterAnimating, 'I');
                observar(w, &QQuickWindow::beforeFrameBegin, 'Q');
                observar(w, &QQuickWindow::beforeSynchronizing, 'S');
                if (auto *vao = w->findChild<QQuickItem *>(QStringLiteral("abismo"))) {
                    m_medida.append(connect(vao, &QQuickItem::heightChanged, this,
                                            [vao, passo] { passo('V', vao->height()); }, Qt::DirectConnection));
                }
            }
            const auto marcar = [this, w, serie](auto sinal, double Quadro::*campo) {
                m_medida.append(connect(w, sinal, this, [this, serie, campo] {
                    QMutexLocker trava(&m_travaDosQuadros);
                    if (serie != m_serie)
                        return;
                    if (campo == &Quadro::sincronizar)
                        m_atual = {};
                    m_atual.*campo = m_relogio.nsecsElapsed() / 1e6;
                    if (campo == &Quadro::troca) {
                        m_quadros.append(m_atual);
                        m_atual = {};
                    }
                }, Qt::DirectConnection));
            };
            marcar(&QQuickWindow::beforeSynchronizing, &Quadro::sincronizar);
            marcar(&QQuickWindow::beforeRendering, &Quadro::desenhar);
            marcar(&QQuickWindow::afterRendering, &Quadro::desenhado);
            marcar(&QQuickWindow::frameSwapped, &Quadro::troca);
            if (p.contains(QStringLiteral("js"))) {
                QString erro;
                avaliar(p.value(QStringLiteral("js")).toString(), &erro);
                if (!erro.isEmpty())
                    r[QStringLiteral("erro")] = erro;
            }
        } else if (c == QLatin1String("medido")) {
            for (const auto &ligacao : std::as_const(m_medida))
                disconnect(ligacao);
            m_medida.clear();
            QMutexLocker trava(&m_travaDosQuadros);
            ++m_serie;
            QJsonArray v, etapas;
            for (const auto &q : std::as_const(m_quadros)) {
                v.append(q.troca);
                etapas.append(QJsonArray { q.sincronizar, q.desenhar, q.desenhado, q.troca });
            }
            r[QStringLiteral("v")] = v;
            r[QStringLiteral("etapas")] = etapas;
            if (!m_passos.isEmpty()) {
                QJsonArray passos;
                for (const auto &e : std::as_const(m_passos))
                    passos.append(QJsonArray{QString(QChar::fromLatin1(e.sinal)), e.quando, e.altura});
                r[QStringLiteral("passos")] = passos;
            }
            r[QStringLiteral("hz")] = w->screen() ? w->screen()->refreshRate() : 0;
        } else {
            throw "pedido desconhecido";
        }
        return r;
    }
    QMutex m_travaDosQuadros;
};

void comecar()
{
    // Os programas que o Rustinho chama não levam o piloto junto.
    qunsetenv("LD_PRELOAD");
    auto *piloto = new Piloto;
    qApp->installEventFilter(piloto);
    // O cursor aceso, sem piscar: duas fotos da mesma tela têm de sair iguais.
    QGuiApplication::styleHints()->setCursorFlashTime(0);
    std::thread([piloto] {
        for (std::string linha; std::getline(std::cin, linha);)
            QMetaObject::invokeMethod(piloto, [piloto, b = QByteArray::fromStdString(linha)] { piloto->pedido(b); },
                                      Qt::QueuedConnection);
    }).detach();
}

} // namespace

Q_COREAPP_STARTUP_FUNCTION(comecar)
