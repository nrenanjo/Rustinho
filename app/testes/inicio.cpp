#include <QAccessible>
#include <QKeyEvent>
#include <QQuickItem>
#include <QQuickWindow>
#include <QQuickItemGrabResult>
#include <QQmlEngine>
#include <QQmlContext>
#include <QtQuickTest/quicktest.h>
#include <QtTest/qtestmouse.h>
#include <QtGui/private/qguiapplication_p.h>
#include <qpa/qplatformintegration.h>
#include <qpa/qplatformaccessibility.h>
using A = QAccessibleActionInterface;
class Prova : public QObject {
    Q_OBJECT
public slots:
    void applicationAvailable() {
        auto p = QGuiApplicationPrivate::platformIntegration()->accessibility();
        if (!p) qFatal("sem plataforma");
        p->setActive(true);
        QAccessible::setActive(true);
        if (!p->isActive() || !QAccessible::isActive()) qFatal("inativa");
    }
    void qmlEngineAvailable(QQmlEngine *e) {
        e->rootContext()->setContextProperty("N", this);
    }
public:
    Q_INVOKABLE QVariantMap ax(QQuickItem *i, int k) {
        auto x = QAccessible::queryAccessibleInterface(i);
        if (!QAccessible::isActive() || !x || !x->isValid() || !x->actionInterface()) qFatal("interface");
        auto a = x->actionInterface();
        QStringList nomes{A::pressAction(), A::toggleAction(), A::setFocusAction()};
        auto lista = a->actionNames();
        for (auto n : lista) if (!nomes.contains(n)) qFatal("acao sem prova");
        if (k >= 0) a->doAction(nomes.at(k));
        auto s = x->state();
        return {{"nome",x->text(QAccessible::Name)},{"tipo",int(x->role())},
            {"marca",bool(s.checkable)},{"fixa",bool(s.checked)},{"fora",bool(s.offscreen||s.invisible)},
            {"inativa",bool(s.disabled)},{"tab",bool(s.focusable)},{"foco",bool(s.focused)},
            {"press",lista.contains(nomes[0])},{"toggle",lista.contains(nomes[1])},{"acoes",lista}};
    }
    Q_INVOKABLE bool tecla(QQuickItem *i, int k, bool d, bool r, const QString &texto = QString()) {
        auto w = i->window();
        if (!w || w->activeFocusItem()!=i) return false;
        QKeyEvent e(d ? QEvent::KeyPress : QEvent::KeyRelease,k,
                    k==Qt::Key_Enter ? Qt::KeypadModifier : Qt::NoModifier,texto,r);
        QCoreApplication::sendEvent(w,&e);
        return true;
    }
    // A chamada QML mouseRelease envia buttons=0 mesmo com o outro botão
    // apertado. Manter a combinação real, como na prova da tela partida.
    Q_INVOKABLE void botao(QQuickItem *item, QPointF posicao, int botao, bool apertar) {
        auto *janela = item->window();
        const auto qual = Qt::MouseButton(botao);
        const QPoint ponto = item->mapToScene(posicao).toPoint();
        if (apertar)
            QTest::mousePress(janela, qual, Qt::NoModifier, ponto);
        else
            QTest::mouseRelease(janela, qual, Qt::NoModifier, ponto);
    }
    Q_INVOKABLE void polir(QQuickItem *i) { i->polish(); }
    // Só o que o programa deixou para a volta seguinte (Qt.callLater): nenhum relógio anda aqui.
    Q_INVOKABLE void agendados() { QCoreApplication::sendPostedEvents(nullptr,QEvent::MetaCall); }
    Q_INVOKABLE QImage copiar(QQuickItemGrabResult *r) { return r->image(); }
    Q_INVOKABLE bool igual(QImage a,QImage b) {
        return !a.isNull() && a==b;
    }
    Q_INVOKABLE bool diferenca(QImage a,QImage b,int limite) {
        auto x=a, y=b;
        int n=0;
        for (int j=0;j<x.height();++j) for (int i=0;i<x.width();++i)
            if (x.pixel(i,j)!=y.pixel(i,j)) { if (i>=limite) return false; ++n; }
        return n>10;
    }
    Q_INVOKABLE bool salvar(QImage r,QString s) { return r.save(s,"PNG"); }
    Q_INVOKABLE bool limpo(QQuickItem *r) {
        for (auto i:r->findChildren<QQuickItem*>()) {
            if (i->objectName().contains("seletor",Qt::CaseInsensitive)) return false;
            auto t=i->property("text").toString();
            if (QStringList{"Dely","Dely noite","Cerejeira","Cerejeira noite"}.contains(t)) return false;
        }
        return true;
    }
    Q_INVOKABLE QColor pixel(QImage r,int x,int y) { return r.pixelColor(x,y); }
};
QUICK_TEST_MAIN_WITH_SETUP(inicio,Prova)
#include "inicio.moc"
