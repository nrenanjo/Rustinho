import QtQuick
import QtQuick.Layouts
import rustinho

// Descartar uma pendência de identificação (024 T119, 02b §7.8): o motivo e a senha do gerente, na mesma janelinha. O núcleo
// recusa o motivo vazio antes de olhar a senha. Ao gerente que está usando o Rustinho a senha não é pedida.
Painel {
    id: descarte
    objectName: "descartarPendencia"
    titulo: "Descartar a pendência"
    // A pendência aberta, como o núcleo a deu.
    property var pendencia: null
    property bool pedeSenha: true
    property string erro: ""
    // A mesma decisão repetida leva a mesma chave: não vale por duas. O motivo mudou, é outra.
    property var _pedido: null
    property bool _descartando: false
    property var quandoLivre: f => f()

    signal motivoMudou(string texto)
    signal descartou(var resposta)
    // Recusado por outro motivo (por exemplo, ela já não espera mais): quem abriu a janelinha decide.
    signal recusou(var resposta)

    function abrirCom(qual, motivoEscrito) {
        pendencia = qual
        motivo.texto = motivoEscrito
        motivo.erro = ""
        erro = ""
        _pedido = null
        _descartando = false
        bloco.comecarSenha()
        const r = Api.chamar("permissao", { acao: "pendencia_xml" })
        pedeSenha = !(r.ok && r.dados.pode)
        open()
    }
    onOpened: motivo.focarSempre()

    function descartar() {
        if (_descartando || pedidoAperto !== 0)
            return
        motivo.erro = ""
        erro = ""
        if (!_pedido || _pedido.motivo !== motivo.texto)
            _pedido = Api.comChave({ id: pendencia.id, acao: "descartar", motivo: motivo.texto })
        _descartando = true
        quandoLivre(() => {
            descarte._descartando = false
            if (descarte.opened)
                descarte._gravar(true)
        })
    }
    // `podePedirSenha`: a senha abre um pedido só; se mesmo com ela o núcleo recusar, ele diz por quê.
    function _gravar(podePedirSenha) {
        const pedido = _pedido
        const r = Api.gravar("xml_pendencia_resolver", pedido, pedido.chaveOperacao)
        if (r.ok) {
            descartou(r)
            close()
        } else if (r.campo === "motivo") {
            motivo.erro = r.erro
            motivo.focarSempre()
        } else if (r.campo === "gerente" && podePedirSenha) {
            pedeSenha = true
            const liberar = bloco.tomarSenha({ comando: "xml_pendencia_resolver", dados: pedido })
            if (liberar)
                Api.chamarAperto(descarte, "gerente_liberar", liberar, l => {
                    if (l.ok)
                        descarte._gravar(false)
                    else
                        bloco.recusarSenha(l)
                })
        } else {
            erro = r.erro
            recusou(r)
        }
    }

    contentItem: ColumnLayout {
        spacing: 16
        MioloDaJanelinha {
            Text {
                objectName: "qualPendencia"
                text: !descarte.pendencia ? "" : [descarte.pendencia.numeroNfe ? "NF " + descarte.pendencia.numeroNfe : "",
                      "Item " + (descarte.pendencia.codigoFornecedor || descarte.pendencia.descricao)].filter(x => x !== "").join("  ·  ")
                textFormat: Text.PlainText
                color: Tema.tintaNo(palette.window)
                font: Tema.letra.corpo
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
            Campo {
                id: motivo
                objectName: "motivoDoDescarte"
                rotulo: "Motivo do descarte"
                entrada.Accessible.name: rotulo
                dica: "Ex.: é um brinde"
                maximo: 200
                Layout.fillWidth: true
                onEditado: descarte.motivoMudou(texto)
                onConfirmado: descarte.pedeSenha ? bloco.focarSenha() : descarte.descartar()
            }
            BlocoDaSenha {
                id: bloco
                objectName: "senhaDoDescarte"
                visible: descarte.pedeSenha
                Layout.fillWidth: true
                onSenhaConfirmada: descarte.descartar()
            }
            Nota {
                objectName: "notaDaSenha"
                visible: descarte.pedeSenha
                text: "Para isto, chame um gerente. A senha vale só para isto, uma vez; você continua no seu usuário."
                font.pixelSize: 14
                Layout.fillWidth: true
            }
        }
        TextoErro {
            objectName: "erroDoDescarte"
            text: descarte.erro
        }
        Botao {
            objectName: "confirmarDescarte"
            text: "Descartar"
            tipo: "perigoSuave"
            Layout.alignment: Qt.AlignRight
            onClicked: descarte.descartar()
        }
    }
}
