#include "rustinho/cpp/tela_partida.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QtMath>
#include <QtGui/QGuiApplication>
#include <QtGui/QInputDevice>
#include <QtGui/QPointingDevice>
#include <QtGui/QImage>
#include <QtGui/QPainter>
#include <QtGui/QStyleHints>
#include <QtGui/qevent.h>
#include <QtQuick/QQuickWindow>
#include <QtQuick/QSGRendererInterface>
#include <QtQuick/QSGRenderNode>
// Cabeçalho interno do Qt: é o único jeito de mudar o lugar de um toque sem perder o resto dele (o começo, a
// velocidade, a pressão). Só usa funções escritas no próprio cabeçalho. O build.rs acha a pasta e para com uma
// mensagem clara se ela faltar.
#include <QtGui/private/qeventpoint_p.h>

#include <cstring>
#include <utility>

namespace {

// O lugar do arquivo arrastado e do menu do botão direito fica num membro protegido, sem função para mudar.
struct LugarDoArraste : QDropEvent {
    static void mudar(QDropEvent *e, qreal y) { (e->*(&LugarDoArraste::m_pos)).setY(y); }
};
#ifndef QT_NO_CONTEXTMENU
struct LugarDoMenu : QContextMenuEvent {
    static void mudar(QContextMenuEvent *e, int y) { (e->*(&LugarDoMenu::m_pos)).setY(y); }
};
#endif

// Veja TelaRemontada.
class Remontagem : public QSGRenderNode
{
public:
    explicit Remontagem(QQuickWindow *janela)
        : m_janela(janela)
    {
        setFlag(QSGNode::UsePreprocess);
    }
    // Em todo quadro: o Qt só redesenha o que mudou, e por cima de linhas já trocadas sairia no lugar errado. Assim ele
    // redesenha tudo o que há atrás deste item antes de as linhas trocarem de novo.
    void preprocess() override { markDirty(QSGNode::DirtyMaterial); }
    StateFlags changedStates() const override { return {}; }
    RenderingFlags flags() const override { return BoundedRectRendering; }
    QRectF rect() const override { return QRectF(QPointF(), tamanho); }
    void render(const RenderState *) override
    {
        auto *pincel = static_cast<QPainter *>(
                m_janela->rendererInterface()->getResource(m_janela, QSGRendererInterface::PainterResource));
        if (!pincel || pincel->device()->devType() != QInternal::Image)
            return;
        // Direto na memória em que o pincel desenha, sem cópia escondida (bits() poderia fazer uma) e sem conta de
        // escala: cada linha troca de lugar inteira.
        auto *imagem = static_cast<QImage *>(pincel->device());
        const qreal pontos = imagem->devicePixelRatio();
        const int comeco = qMax(0, qRound(inicio * pontos));
        const qreal fimExato = (inicio + tamanho.height()) * pontos;
        const int fim = qMin(imagem->height(), qRound(fimExato));
        const int alturaDoAbismo = qMin(qRound(vao * pontos), fim - comeco);
        if (alturaDoAbismo <= 0)
            return;
        // Numa escala fracionada, a janela pode terminar no meio de um ponto da tela (861 a 125% são 1076,25). O Qt às
        // vezes deixa a última linha sem pintar, e no meio da tela ela apareceria: vale a linha de cima dela.
        const int ultima = fimExato - fim > 0.001 ? fim - 2 : fim - 1;
        const qsizetype largura = qsizetype(imagem->width()) * imagem->depth() / 8;
        const auto linha = [imagem](int y) { return const_cast<uchar *>(imagem->constScanLine(y)); };
        if (noLugar) {
            // Só a tela anda. Cada parte, na ordem em que nenhuma linha é trocada antes de ser lida.
            const int abre = comeco + qRound(corte * pontos);
            const int sobem = qRound(sobe * pontos);
            for (int y = comeco; sobem > 0 && y < abre; ++y)
                std::memcpy(linha(y), linha(y + sobem), largura);
            const int descem = alturaDoAbismo - sobem;
            for (int y = fim - 1; descem > 0 && y >= abre + alturaDoAbismo; --y)
                std::memcpy(linha(y), linha(y - descem), largura);
            return;
        }
        QByteArray abismo;
        abismo.reserve(largura * alturaDoAbismo);
        for (int y = fim - alturaDoAbismo; y < fim; ++y)
            abismo.append(reinterpret_cast<const char *>(linha(qMin(y, ultima))), largura);
        for (int y = fim - 1; y >= comeco + alturaDoAbismo; --y)
            std::memcpy(linha(y), linha(y - alturaDoAbismo), largura);
        for (int y = 0; y < alturaDoAbismo; ++y)
            std::memcpy(linha(comeco + y), abismo.constData() + y * largura, largura);
    }

    qreal inicio = 0;
    qreal vao = 0;
    bool noLugar = false;
    qreal corte = 0;
    qreal sobe = 0;
    QSizeF tamanho;

private:
    QQuickWindow *m_janela;
};

bool ehLista(const QObject *quem)
{
    return quem && quem->inherits("QQuickFlickable");
}

// Já é um arrasto, e não um clique: a lista que anda, a barra de rolagem, o texto sendo marcado.
bool arrastando(const QQuickItem *item)
{
    return item && (item->keepMouseGrab() || item->keepTouchGrab() || item->property("dragging").toBool());
}

bool dentroDeListaQueRola(const QQuickItem *item)
{
    for (const auto *i = item->parentItem(); i; i = i->parentItem())
        if (ehLista(i) && i->property("interactive").toBool() && i->property("contentHeight").toReal() > i->height())
            return true;
    return false;
}

} // namespace

EntradaPartida::EntradaPartida(QObject *pai)
    : QObject(pai)
{
    // No programa, e não na janela: a camada das janelinhas também observa os eventos da janela, e precisa ver o lugar
    // já trocado, qualquer que seja a ordem em que cada um foi criado.
    qApp->installEventFilter(this);
}

EntradaPartida::~EntradaPartida() = default;

void EntradaPartida::setAlvo(QObject *alvo)
{
    auto *janela = qobject_cast<QQuickWindow *>(alvo);
    if (janela == m_janela)
        return;
    m_janela = janela;
    m_apertos.clear();
    m_descartados.clear();
    m_ponteiroDentro = false;
    conferirGesto();
    emit alvoMudou();
    emit densidadeMudou();
}

void EntradaPartida::setCorte(qreal corte)
{
    if (qFuzzyCompare(1 + corte, 1 + m_corte))
        return;
    m_corte = corte;
    emit medidasMudaram();
    reverPonteiro();
}

void EntradaPartida::setVao(qreal vao)
{
    if (qFuzzyCompare(1 + vao, 1 + m_vao))
        return;
    m_vao = vao;
    emit medidasMudaram();
    reverPonteiro();
}

EntradaPartida::Lado EntradaPartida::ladoDe(qreal y) const
{
    return m_vao > 0 && y >= m_corte && y < m_corte + m_vao ? Abismo : Tela;
}

qreal EntradaPartida::porDentro(qreal y, Lado lado) const
{
    if (m_vao <= 0 || m_noLugar)
        return y;
    // Sem prender nas beiradas: quem apertou no abismo e saiu dele está fora dele, e a soltura não conta como clique.
    if (lado == Abismo)
        return y - m_corte + (m_janela->height() - m_vao);
    // Um arrasto que atravessa o abismo espera no corte e continua do outro lado: a linha fica embaixo do dedo.
    return y < m_corte ? y : (y < m_corte + m_vao ? m_corte : y - m_vao);
}

// O menu do botão direito só guarda pontos inteiros. A 125% e 150% o corte pode cair no meio de um deles: vale o inteiro
// mais perto que ainda é do mesmo pedaço da tela.
int EntradaPartida::inteiroPorDentro(int y) const
{
    const qreal dentro = porDentro(y, Tela);
    const qreal de = y < m_corte ? 0 : m_corte;
    const qreal ate = y < m_corte ? m_corte : m_janela->height() - m_vao;
    const int perto = qRound(dentro);
    return perto < de ? qCeil(dentro) : (perto >= ate ? qCeil(dentro) - 1 : perto);
}

// Um botão ou uma linha que o corte atravessa continua por dentro dos dois lados dele, e o arrasto espera no corte
// enquanto o dedo passa pelo abismo. Sem isto, o botão acharia que o dedo nunca saiu dele: arrastar para fora, que é o
// jeito de desistir, valeria como clique. Só para o gesto que começou na tela. Devolve o lugar de dentro, já acertado.
QPointF EntradaPartida::semCliqueErrado(QPointerEvent *evento, QEventPoint &ponto, const Troca &troca, QPointF dentro)
{
    const Aperto &aperto = *troca.aperto;
    const qreal visto = ponto.position().y();
    const bool noAbismo = ladoDe(visto) == Abismo;
    const bool deCima = aperto.inicio.y() < m_corte;
    const qreal limite = QGuiApplication::styleHints()->startDragDistance();
    const bool passouDoLimite = qAbs(visto - aperto.visto) > limite;
    QObject *quem = evento->exclusiveGrabber(ponto);
    auto *item = qobject_cast<QQuickItem *>(quem);
    if (noAbismo && troca.solta) {
        // A lista que já anda termina o arrasto dela. Qualquer outro perde o toque antes da soltura, e não há clique.
        if (ehLista(item) && arrastando(item))
            return dentro;
        // O TapHandler não segura o toque, só o acompanha. Quando deixa de acompanhar, ele dá o clique se a soltura
        // estiver dentro do item dele: aqui ela está longe de tudo. O mover() põe o ponto no lugar logo depois.
        const QPointF longe(-1e6, -1e6);
        QMutableEventPoint::setPosition(ponto, longe);
        QMutableEventPoint::setScenePosition(ponto, longe);
        for (const auto &observador : evento->passiveGrabbers(ponto))
            if (observador && observador->inherits("QQuickTapHandler"))
                evento->removePassiveGrabber(ponto, observador);
        // A raiz da cena o toma e o larga em seguida: só quem perde o toque para outro sabe que ele foi cancelado.
        if (quem) {
            evento->setExclusiveGrabber(ponto, m_janela->contentItem());
            evento->setExclusiveGrabber(ponto, nullptr);
        }
    } else if (arrastando(item)) {
        return dentro;
    } else if (noAbismo && item && !ehLista(item) && (passouDoLimite || !dentroDeListaQueRola(item))) {
        // O botão vê o dedo sair pela beirada do corte e deixa de parecer apertado. Se o dedo voltar, ele volta também.
        // Dentro de uma lista que rola é como sem o abismo: até o limite do arrasto ele continua apertado; depois a lista
        // toma o gesto, e voltar ao botão não é mais um clique.
        const QRectF caixa = item->mapRectToScene(QRectF(QPointF(), item->size()));
        const qreal andar = passouDoLimite ? limite + 1 : 0;
        dentro.setY(deCima ? qMax(qMax(m_corte, caixa.bottom()) + 1, aperto.inicio.y() + andar)
                           : qMin(qMin(m_corte, caixa.top()) - 1, aperto.inicio.y() - andar));
    }
    // Um TapHandler dá o clique (ou o toque demorado) enquanto o dedo não passa do limite do arrasto. O que a pessoa
    // andou por cima do abismo tem de contar, e por dentro não conta: o dedo passa do limite para o lado.
    const QPointF andou = dentro - aperto.inicio;
    if (passouDoLimite && qAbs(andou.x()) <= limite && qAbs(andou.y()) <= limite)
        dentro.setX(aperto.inicio.x() + (aperto.inicio.x() < m_janela->width() / 2.0 ? limite + 1 : -limite - 1));
    return dentro;
}

// Leva o ponto ao lugar de dentro e devolve quanto ele andou na tela do computador (o entregar() desfaz isso depois).
QPointF EntradaPartida::mover(QPointerEvent *evento, QEventPoint &ponto, const Troca &troca)
{
    const QPointF visto = ponto.position();
    QPointF dentro(visto.x(), porDentro(visto.y(), troca.lado));
    if (troca.aperto && troca.lado == Tela)
        dentro = semCliqueErrado(evento, ponto, troca, dentro);
    QMutableEventPoint::setPosition(ponto, dentro);
    QMutableEventPoint::setScenePosition(ponto, dentro);
    // As posições na tela do computador vão junto. A lista mede o arrasto do lugar de dentro até o começo dele na tela
    // do computador: se só um dos dois mudasse, ela saltaria a altura do abismo.
    const QPointF global = m_janela->mapToGlobal(dentro);
    const QPointF andou = global - ponto.globalPosition();
    QMutableEventPoint::setGlobalPosition(ponto, global);
    QMutableEventPoint::setGlobalLastPosition(ponto, ponto.globalLastPosition() + andou);
    QMutableEventPoint::setGlobalGrabPosition(ponto, ponto.globalGrabPosition() + andou);
    // O começo é o lugar de dentro em que o gesto começou: a distância até ele não conta o abismo atravessado.
    QMutableEventPoint::setGlobalPressPosition(ponto, troca.aperto ? m_janela->mapToGlobal(troca.aperto->inicio)
                                                                   : ponto.globalPressPosition() + andou);
    return andou;
}

// Entrega o evento às telas com os pontos no lugar de dentro e, depois, devolve a eles as posições na tela do
// computador. O Qt guarda o mesmo ponto para o evento seguinte e tira dele a velocidade: com a posição de dentro, ele
// acharia que o dedo correu a altura do abismo, e a lista dispararia ao soltar.
void EntradaPartida::entregar(QPointerEvent *evento, const QList<Troca> &trocas)
{
    struct Antes {
        QPointF global, comeco, ultimo, andou;
    };
    QList<Antes> antes;
    antes.reserve(trocas.size());
    for (qsizetype i = 0; i < trocas.size(); ++i) {
        QEventPoint &ponto = evento->point(i);
        Antes a { ponto.globalPosition(), ponto.globalPressPosition(), ponto.globalLastPosition(), {} };
        a.andou = mover(evento, ponto, trocas[i]);
        antes.append(a);
    }
    // A tela pode abrir uma janela do sistema no meio da entrega, e outros eventos passam por aqui antes de ela acabar.
    // Pode também fechar o programa: depois da entrega, só o evento (que é de quem o mandou) ainda existe com certeza.
    const QPointer<EntradaPartida> eu(this);
    const QPointerEvent *anterior = std::exchange(m_entregando, evento);
    QCoreApplication::sendEvent(m_janela, evento);
    if (eu)
        m_entregando = anterior;
    for (qsizetype i = 0; i < antes.size(); ++i) {
        QEventPoint &ponto = evento->point(i);
        QMutableEventPoint::setGlobalPosition(ponto, antes[i].global);
        QMutableEventPoint::setGlobalPressPosition(ponto, antes[i].comeco);
        QMutableEventPoint::setGlobalLastPosition(ponto, antes[i].ultimo);
        // Este a tela pode ter mudado na entrega: quem segura o ponto anota onde o segurou.
        QMutableEventPoint::setGlobalGrabPosition(ponto, ponto.globalGrabPosition() - antes[i].andou);
    }
}

bool EntradaPartida::eventFilter(QObject *objeto, QEvent *evento)
{
    if (!m_janela || objeto != m_janela.data() || evento == m_entregando)
        return false;
    switch (evento->type()) {
#if QT_VERSION >= QT_VERSION_CHECK(6, 6, 0)
    case QEvent::DevicePixelRatioChange:
        emit densidadeMudou();
        return false;
#endif
    case QEvent::Leave:
        m_ponteiroDentro = false;
        return false;
    // O atalho da tela não chega a ser uma tecla dela: só este aviso passa por aqui.
    case QEvent::KeyPress:
    case QEvent::ShortcutOverride:
        emit teclou();
        return false;
    case QEvent::DragEnter:
    case QEvent::DragMove:
    case QEvent::Drop: {
        auto *arraste = static_cast<QDropEvent *>(evento);
        if (m_ligada && m_vao > 0 && !m_noLugar)
            LugarDoArraste::mudar(arraste, porDentro(arraste->position().y(), ladoDe(arraste->position().y())));
        return false;
    }
#ifndef QT_NO_CONTEXTMENU
    case QEvent::ContextMenu: {
        auto *menu = static_cast<QContextMenuEvent *>(evento);
        if (m_descartar || !m_descartados.isEmpty()) {
            evento->accept();
            return true;
        }
        if (!m_ligada || m_vao <= 0 || m_noLugar)
            return false;
        // Do Qt 6.9 em diante, é o próprio Qt que faz o pedido de menu do botão direito, no meio da entrega do clique: ele
        // já vem no lugar de dentro, e trocar de novo o levaria para longe (ou o perderia no abismo). O pedido do sistema
        // (o do Windows, a tecla de menu) é espontâneo.
        if (m_entregando && !evento->spontaneous()) {
            const bool doAbismo = m_entregando->pointCount() > 0
                    && m_entregando->points().first().scenePosition().y() >= m_janela->height() - m_vao;
            if (doAbismo)
                evento->accept();
            return doAbismo;
        }
        // O abismo não tem menu. Se o pedido seguisse, o Qt o levaria também a quem está atrás, e a última linha da tela
        // termina exatamente onde o abismo começa.
        if (ladoDe(menu->y()) == Abismo) {
            evento->accept();
            return true;
        }
        LugarDoMenu::mudar(menu, inteiroPorDentro(menu->y()));
        return false;
    }
#endif
    default:
        return evento->isPointerEvent() && !reenviado(evento) && ponteiro(static_cast<QPointerEvent *>(evento));
    }
}

// O aperto que o próprio programa guarda e manda de novo à janela: a lista que corre com o pressDelay ligado (veja
// ArrastoLista.qml) segura o aperto e o reenvia depois, ao soltar ou quando passa o tempo. Ele já está no lugar de dentro,
// e o gesto já foi anotado quando veio do sistema: trocar de novo o levaria para outro lugar e deixaria um gesto que não
// acaba. O que vem do sistema é sempre espontâneo. A entrada e a roda continuam pelo caminho de sempre: só o sistema as
// manda, e uma entrada feita pelo Qt (ao fechar uma janela por cima) vem no lugar visto.
bool EntradaPartida::reenviado(const QEvent *evento)
{
    if (evento->spontaneous())
        return false;
    switch (evento->type()) {
    case QEvent::MouseButtonPress:
    case QEvent::MouseButtonRelease:
    case QEvent::MouseButtonDblClick:
    case QEvent::MouseMove:
    case QEvent::TouchBegin:
    case QEvent::TouchUpdate:
    case QEvent::TouchEnd:
    case QEvent::TouchCancel:
    case QEvent::TabletPress:
    case QEvent::TabletMove:
    case QEvent::TabletRelease:
        return true;
    default:
        return false;
    }
}

// Verdadeiro: o evento termina aqui, ou porque já foi entregue ou porque nenhuma tela deve recebê-lo.
bool EntradaPartida::ponteiro(QPointerEvent *evento)
{
    if (evento->isSinglePointEvent())
        return umPonto(static_cast<QSinglePointEvent *>(evento));

    const void *aparelho = evento->pointingDevice();
    const QEvent::Type tipo = evento->type();
    if (tipo == QEvent::TouchCancel) {
        const bool descartado = m_descartados.contains(aparelho);
        esquecer(aparelho);
        return descartado;
    }
    // O primeiro dedo: o que ficou de um toque sem soltura não vale mais.
    if (tipo == QEvent::TouchBegin) {
        esquecer(aparelho);
        if (m_descartar)
            m_descartados.insert(aparelho);
        comecouGesto();
    }
    if (m_descartados.contains(aparelho)) {
        // Aceito, para o Qt não o repetir como se fosse do mouse.
        evento->accept();
        if (tipo == QEvent::TouchEnd)
            esquecer(aparelho);
        return true;
    }
    QList<Troca> trocas;
    for (qsizetype i = 0; i < evento->pointCount(); ++i) {
        const QEventPoint &ponto = evento->point(i);
        const Chave chave(aparelho, ponto.id());
        auto achado = m_apertos.find(chave);
        if (achado == m_apertos.end()) {
            const Lado lado = ladoDe(ponto.position().y());
            const qreal y = m_ligada ? porDentro(ponto.position().y(), lado) : ponto.position().y();
            achado = m_apertos.insert(chave, { lado, QPointF(ponto.position().x(), y), ponto.position().y() });
            emit apertou(ponto.position().x(), y);
        }
        const bool solta = ponto.state() == QEventPoint::Released;
        trocas.append({ achado->lado, solta, *achado });
        if (solta)
            m_apertos.erase(achado);
    }
    if (tipo == QEvent::TouchEnd)
        esquecer(aparelho);
    // Com o abismo fechado, ou com uma janelinha nele, nada muda em evento nenhum.
    if (!m_ligada || m_vao <= 0 || m_noLugar)
        return false;
    entregar(evento, trocas);
    return true;
}

// Mouse, caneta e gesto do touchpad.
bool EntradaPartida::umPonto(QSinglePointEvent *evento)
{
    const void *aparelho = evento->pointingDevice();
    const QEvent::Type tipo = evento->type();
    const QPointF visto = evento->point(0).position();
    const Chave chave(aparelho, 0);
    const bool roda = tipo == QEvent::Wheel;
    // Só o mouse e a caneta apertam e soltam. A roda e o gesto do touchpad também têm começo e fim, mas não seguram
    // nada: valem pelo lugar em que o ponteiro está.
    const bool aperta = tipo == QEvent::MouseButtonPress || tipo == QEvent::MouseButtonDblClick
            || tipo == QEvent::TabletPress;
    const bool solta = tipo == QEvent::MouseButtonRelease || tipo == QEvent::TabletRelease;
    const bool anda = tipo == QEvent::MouseMove || tipo == QEvent::TabletMove;
    const bool doBotao = aperta || solta || anda;

    if ((tipo == QEvent::MouseMove || tipo == QEvent::Enter)
            && evento->pointingDevice()->type() != QInputDevice::DeviceType::TouchScreen) {
        m_ponteiroDentro = true;
        m_ponteiro = visto;
    }
    // Nenhum botão apertado, e a soltura não veio: outra janela a recebeu.
    if (anda && evento->buttons() == Qt::NoButton)
        esquecer(aparelho);

    if (aperta && !m_apertos.contains(chave) && !m_descartados.contains(aparelho)) {
        if (m_descartar) {
            m_descartados.insert(aparelho);
        } else {
            const Lado lado = ladoDe(visto.y());
            const qreal y = m_ligada ? porDentro(visto.y(), lado) : visto.y();
            m_apertos.insert(chave, { lado, QPointF(visto.x(), y), visto.y() });
            emit apertou(visto.x(), y);
        }
        comecouGesto();
    }
    const bool acabou = solta && evento->buttons() == Qt::NoButton;
    if (doBotao && m_descartados.contains(aparelho)) {
        evento->accept();
        if (acabou)
            esquecer(aparelho);
        return true;
    }

    const auto achado = m_apertos.constFind(chave);
    const bool apertado = achado != m_apertos.constEnd();
    const Lado lado = apertado ? achado->lado : ladoDe(visto.y());
    if (roda && lado == Abismo && m_ligada) {
        const auto *giro = static_cast<QWheelEvent *>(evento);
        emit rodaNoAbismo(giro->angleDelta(), giro->pixelDelta());
        evento->accept();
        return true;
    }
    Troca troca { lado, solta, {} };
    if (apertado && doBotao)
        troca.aperto = *achado;
    if (acabou)
        esquecer(aparelho);
    // Com o abismo fechado, ou com uma janelinha nele, nada muda em evento nenhum.
    if (!m_ligada || m_vao <= 0 || m_noLugar)
        return false;
    entregar(evento, { troca });
    return true;
}

void EntradaPartida::esquecer(const void *aparelho)
{
    m_descartados.remove(aparelho);
    for (auto it = m_apertos.begin(); it != m_apertos.end();)
        it = it.key().first == aparelho ? m_apertos.erase(it) : std::next(it);
    // Depois da entrega: quem abre ou fecha o abismo só pode mexer na tela quando a soltura já chegou a ela.
    if (m_gesto && !m_conferenciaPedida) {
        m_conferenciaPedida = true;
        QMetaObject::invokeMethod(this, &EntradaPartida::conferirGesto, Qt::QueuedConnection);
    }
}

void EntradaPartida::comecouGesto()
{
    if (m_gesto)
        return;
    m_gesto = true;
    emit gestoMudou();
}

void EntradaPartida::conferirGesto()
{
    m_conferenciaPedida = false;
    if (!m_gesto || !m_apertos.isEmpty() || !m_descartados.isEmpty())
        return;
    m_gesto = false;
    emit gestoMudou();
    reverPonteiro();
}

// A tela andou embaixo do ponteiro parado: sem um movimento dele, o realce ficaria na linha que saiu dali.
void EntradaPartida::reverPonteiro()
{
    if (m_revisaoPedida || !m_ponteiroDentro)
        return;
    m_revisaoPedida = true;
    QMetaObject::invokeMethod(this, [this] {
        m_revisaoPedida = false;
        if (!m_janela || !m_ponteiroDentro || m_gesto)
            return;
        QMouseEvent parado(QEvent::MouseMove, m_ponteiro, m_ponteiro, m_janela->mapToGlobal(m_ponteiro), Qt::NoButton,
                           Qt::NoButton, QGuiApplication::keyboardModifiers());
        // Feito aqui, e não pelo sistema: troca o lugar como se viesse dele (veja reenviado()). Com o abismo fechado, vai
        // como está.
        if (!ponteiro(&parado))
            QCoreApplication::sendEvent(m_janela, &parado);
    }, Qt::QueuedConnection);
}

TelaRemontada::TelaRemontada(QQuickItem *pai)
    : QQuickItem(pai)
{
    setFlag(ItemHasContents);
}

void TelaRemontada::setVao(qreal vao)
{
    if (qFuzzyCompare(1 + vao, 1 + m_vao))
        return;
    m_vao = vao;
    emit vaoMudou();
    update();
}

void TelaRemontada::setNoLugar(bool noLugar)
{
    if (noLugar == m_noLugar)
        return;
    m_noLugar = noLugar;
    emit lugarMudou();
    update();
}

void TelaRemontada::setCorte(qreal corte)
{
    if (qFuzzyCompare(1 + corte, 1 + m_corte))
        return;
    m_corte = corte;
    emit lugarMudou();
    update();
}

void TelaRemontada::setSobe(qreal sobe)
{
    if (qFuzzyCompare(1 + sobe, 1 + m_sobe))
        return;
    m_sobe = sobe;
    emit lugarMudou();
    update();
}

void TelaRemontada::geometryChange(const QRectF &nova, const QRectF &antiga)
{
    QQuickItem::geometryChange(nova, antiga);
    update();
}

QSGNode *TelaRemontada::updatePaintNode(QSGNode *antigo, UpdatePaintNodeData *)
{
    // Com placa de vídeo não há imagem para mexer; quem parte a tela lá é a TelaPartida.qml.
    if (window()->rendererInterface()->graphicsApi() != QSGRendererInterface::Software || m_vao <= 0) {
        delete antigo;
        return nullptr;
    }
    auto *no = static_cast<Remontagem *>(antigo);
    if (!no)
        no = new Remontagem(window());
    no->inicio = mapToScene(QPointF()).y();
    no->vao = m_vao;
    no->noLugar = m_noLugar;
    no->corte = m_corte;
    no->sobe = m_sobe;
    no->tamanho = size();
    no->markDirty(QSGNode::DirtyMaterial);
    return no;
}
