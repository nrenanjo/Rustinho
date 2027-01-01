// O abismo de notificações (0.9.20, etapa 1): o que a pessoa vê e toca na tela partida, trocado pelo lugar de dentro.
#pragma once

#include <QtCore/QHash>
#include <QtCore/QList>
#include <QtCore/QObject>
#include <QtCore/QPair>
#include <QtCore/QPoint>
#include <QtCore/QPointF>
#include <QtCore/QPointer>
#include <QtCore/QSet>
#include <QtQmlIntegration/qqmlintegration.h>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>

#include <optional>

class QPointerEvent;
class QEventPoint;
class QSinglePointEvent;

// Com o abismo aberto, a tela aparece em três partes (veja TelaPartida.qml): a de cima, o abismo e a de baixo, que
// desceu. Por dentro ela continua inteira, com o abismo no fim. Este objeto troca a altura vista pela altura de dentro
// em tudo o que aponta para um lugar da janela (mouse, dedo, caneta, roda, menu do botão direito e arquivo arrastado),
// antes de qualquer tela receber. As telas não sabem que existe um abismo.
//
// Medidas em pontos da janela: A = altura dela, `corte` = onde a tela se parte, `vao` = altura do abismo agora.
//
//   visto                      por dentro
//   0 até corte                o mesmo lugar
//   corte até corte + vao      A - vao até A        (o abismo)
//   corte + vao até A          corte até A - vao    (a parte de baixo, que desceu `vao`)
//
// Com uma janelinha dentro do vão (`noLugar`), tudo já está onde se vê, e a tela em volta não responde: nada troca de lugar.
class EntradaPartida : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    // A janela (o Window.window de um item dela).
    Q_PROPERTY(QObject *alvo READ alvo WRITE setAlvo NOTIFY alvoMudou)
    // Falso: não troca nada. Só o teste desliga, para provar que ele pega um clique no lugar errado.
    Q_PROPERTY(bool ligada MEMBER m_ligada NOTIFY ligadaMudou)
    Q_PROPERTY(qreal corte READ corte WRITE setCorte NOTIFY medidasMudaram)
    Q_PROPERTY(qreal vao READ vao WRITE setVao NOTIFY medidasMudaram)
    // Há uma janelinha no vão: `corte` e `vao` dizem só onde estão as pílulas, para a roda chegar a elas.
    Q_PROPERTY(bool noLugar MEMBER m_noLugar NOTIFY noLugarMudou)
    // Enquanto a tela se move (N6): o toque que começa agora não vai para lugar nenhum, até soltar.
    Q_PROPERTY(bool descartar MEMBER m_descartar NOTIFY descartarMudou)
    // Há um botão ou dedo apertado. Só volta a falso depois de a soltura ser entregue às telas.
    Q_PROPERTY(bool gesto READ gesto NOTIFY gestoMudou)
    // Quantos pontos da tela cabem num ponto da janela (1,25 na escala de 125%).
    Q_PROPERTY(qreal densidade READ densidade NOTIFY densidadeMudou)

public:
    explicit EntradaPartida(QObject *pai = nullptr);
    ~EntradaPartida() override;

    QObject *alvo() const { return m_janela; }
    void setAlvo(QObject *alvo);
    qreal corte() const { return m_corte; }
    void setCorte(qreal corte);
    qreal vao() const { return m_vao; }
    void setVao(qreal vao);
    bool gesto() const { return m_gesto; }
    qreal densidade() const { return m_janela ? m_janela->devicePixelRatio() : 1.0; }

    bool eventFilter(QObject *objeto, QEvent *evento) override;

signals:
    void alvoMudou();
    void ligadaMudou();
    void medidasMudaram();
    void descartarMudou();
    void noLugarMudou();
    void gestoMudou();
    void densidadeMudou();
    // A roda do mouse em cima do abismo. Vai direto a ele: com uma janelinha aberta, o Qt a engoliria antes.
    void rodaNoAbismo(const QPoint &angulo, const QPoint &pontos);
    // O lugar de dentro em que a pessoa apertou, e uma tecla: quem abre o vão quer saber qual foi o último gesto dela. Vem
    // antes de a tela receber.
    void apertou(qreal x, qreal y);
    void teclou();

private:
    enum Lado { Tela, Abismo };
    // Um dedo ou botão apertado: o lado em que começou, o lugar de dentro em que começou e a altura vista.
    struct Aperto {
        Lado lado;
        QPointF inicio;
        qreal visto;
    };
    // Para onde levar cada ponto de um evento: o lado dele, se é a soltura e, se há botão ou dedo apertado, o começo do
    // gesto.
    struct Troca {
        Lado lado;
        bool solta;
        std::optional<Aperto> aperto;
    };
    using Chave = QPair<const void *, int>; // o aparelho e o número do dedo

    static bool reenviado(const QEvent *evento);
    Lado ladoDe(qreal y) const;
    qreal porDentro(qreal y, Lado lado) const;
    int inteiroPorDentro(int y) const; // só para um ponto da tela, e não do abismo
    bool ponteiro(QPointerEvent *evento);
    bool umPonto(QSinglePointEvent *evento);
    QPointF semCliqueErrado(QPointerEvent *evento, QEventPoint &ponto, const Troca &troca, QPointF dentro);
    QPointF mover(QPointerEvent *evento, QEventPoint &ponto, const Troca &troca);
    void entregar(QPointerEvent *evento, const QList<Troca> &trocas);
    void esquecer(const void *aparelho);
    void comecouGesto();
    void conferirGesto();
    void reverPonteiro();

    QPointer<QQuickWindow> m_janela;
    const QPointerEvent *m_entregando = nullptr; // o evento já trocado, a caminho das telas
    bool m_ligada = true;
    bool m_descartar = false;
    bool m_noLugar = false;
    bool m_gesto = false;
    bool m_conferenciaPedida = false;
    bool m_revisaoPedida = false;
    qreal m_corte = 0;
    qreal m_vao = 0;
    QHash<Chave, Aperto> m_apertos;
    QSet<const void *> m_descartados; // aparelhos com um toque descartado em curso
    // Onde está o ponteiro do mouse (visto), para refazer o realce quando a tela se move embaixo dele.
    bool m_ponteiroDentro = false;
    QPointF m_ponteiro;
};

// No desenho por processador, quem parte a tela é este item. Ele vai do corte até o fim da janela, na frente de tudo:
// depois de a tela pronta, troca de lugar as linhas da própria imagem, e o abismo (que está no fim) sobe até o corte. As
// letras ficam idênticas e nada é desenhado duas vezes. As imagens (ShaderEffectSource) que servem à placa de vídeo não
// servem aqui: em qualquer escala diferente de 100%, o Qt 6.8 e o 6.12 tiram o pedaço do lugar errado.
class TelaRemontada : public QQuickItem
{
    Q_OBJECT
    QML_ELEMENT
    // A altura do abismo agora: as últimas linhas deste item, que vão para o começo dele.
    Q_PROPERTY(qreal vao READ vao WRITE setVao NOTIFY vaoMudou)
    // Com uma janelinha no vão, este item fica atrás dele, e o vão é desenhado depois, já no lugar. Aqui só anda a tela: o que
    // está entre o começo deste item e o corte sobe `sobe`, e o que está embaixo do corte desce até o fim do vão. `corte` é
    // onde o vão começa, contado do começo deste item.
    Q_PROPERTY(bool noLugar MEMBER m_noLugar WRITE setNoLugar NOTIFY lugarMudou)
    Q_PROPERTY(qreal corte MEMBER m_corte WRITE setCorte NOTIFY lugarMudou)
    Q_PROPERTY(qreal sobe MEMBER m_sobe WRITE setSobe NOTIFY lugarMudou)

public:
    explicit TelaRemontada(QQuickItem *pai = nullptr);
    qreal vao() const { return m_vao; }
    void setVao(qreal vao);
    void setNoLugar(bool noLugar);
    void setCorte(qreal corte);
    void setSobe(qreal sobe);

signals:
    void vaoMudou();
    void lugarMudou();

protected:
    QSGNode *updatePaintNode(QSGNode *antigo, UpdatePaintNodeData *) override;
    void geometryChange(const QRectF &nova, const QRectF &antiga) override;

private:
    qreal m_vao = 0;
    bool m_noLugar = false;
    qreal m_corte = 0;
    qreal m_sobe = 0;
};
