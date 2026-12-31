import QtQuick
import QtQuick.Layouts
import rustinho

// 017 (T012; desenho v2 §4.1, M-25): o gerente que esqueceu a senha entra com o nome e o código de recuperação e cria
// outra senha. O nome que não existe, o código errado e o operador recebem a mesma resposta, que vem do núcleo.
// O código e as senhas ficam só nos campos, e os campos se esvaziam ao fechar.
Painel {
    id: esqueci
    objectName: "janelaEsqueciASenha"
    // A senha nova já vale, e falta entrar com ela.
    signal senhaTrocada(string texto, string usuarioId)

    property string cadastroId: ""
    property bool enviando: false
    property string erroGeral: ""
    // A última mudança da conta: a pessoa lê o que isso quer dizer antes de a senha mudar.
    property string ultimaMudanca: ""

    titulo: "Esqueci minha senha"
    width: Math.min(Tema.medida.janelinha, Tema.largura - 24)
    voltarUmPasso: () => {
        if (enviando)
            return true
        if (ultimaMudanca === "")
            return false
        ultimaMudanca = ""
        senhaNova.focar()
        return true
    }
    onClosed: {
        if (enviando)
            Api.esperarNaJanela("entrar_com_codigo", espera.texto)
        limpar()
    }

    function limpar() {
        for (const c of [nome, codigo, senhaNova, senhaNova2]) {
            c.texto = ""
            c.erro = ""
        }
        cadastroId = ""
        erroGeral = ""
        ultimaMudanca = ""
    }
    // Quando há homônimos, a escolha fica fixa até fechar. Só o rótulo leva a data e o final do cadastro.
    function abrir(deQuem, escolhido, rotulo) {
        if (opened || enviando)
            return
        limpar()
        cadastroId = escolhido || ""
        nome.rotulo = rotulo && rotulo !== deQuem ? rotulo : "Seu nome no cadastro"
        nome.somenteLeitura = !!rotulo
        nome.texto = deQuem || ""
        open()
        const primeiro = nome.texto === "" ? nome : codigo
        primeiro.focar()
    }
    function falta(campo, texto) {
        campo.erro = texto
        campo.focar()
    }
    function entrar(ciente) {
        if (enviando || !opened || (ultimaMudanca !== "" && !ciente))
            return
        erroGeral = ""
        for (const c of [nome, codigo, senhaNova, senhaNova2])
            c.erro = ""
        if (nome.texto.trim() === "")
            return falta(nome, "Digite o nome do seu cadastro.")
        if (codigo.texto.trim() === "")
            return falta(codigo, "Digite o código que você guardou.")
        if (senhaNova.texto === "")
            return falta(senhaNova, "Crie a sua senha nova.")
        if (senhaNova.texto !== senhaNova2.texto) {
            senhaNova2.texto = ""
            return falta(senhaNova2, "As duas senhas não são iguais.")
        }
        enviando = true
        Api.chamarDemorado("entrar_com_codigo", {
            id: cadastroId || null, nome: nome.texto, codigo: codigo.texto, senhaNova: senhaNova.texto, senhaNova2: senhaNova2.texto,
            ciente: ciente === true
        }, espera.texto, r => {
            enviando = false
            if (r.ok && r.dados.entrou) {
                close()
                ServicosDaTela.entrou(r.dados)
            } else if (r.ok && r.dados.ultimaMudanca) {
                if (opened) {
                    ultimaMudanca = r.dados.ultimaMudanca
                    focarNaSeta()
                }
            } else if (r.ok) {
                close()
                senhaTrocada(r.dados.texto, r.dados.usuarioId)
            } else if (!opened) {
                ServicosDaTela.avisar(r.erro, "erro")
            } else {
                recusado(r)
            }
        }, true)
    }
    // O motivo aparece no campo dele. O nome e o código ficam como estavam, para conferir as letras.
    function recusado(r) {
        ultimaMudanca = ""
        const campo = { codigo: codigo, senhaNova: senhaNova, senhaNova2: senhaNova2 }[r.campo]
        if (!campo) {
            erroGeral = r.erro
            codigo.focar()
            return
        }
        if (campo === senhaNova)
            senhaNova.texto = ""
        if (campo !== codigo)
            senhaNova2.texto = ""
        falta(campo, r.erro)
    }

    contentItem: ColumnLayout {
        spacing: 18
        MioloDaJanelinha {
            id: miolo
            enabled: !esqueci.enviando
            campoAVista: true
            Text {
                objectName: "textoDoEsqueci"
                visible: esqueci.ultimaMudanca === ""
                text: "Se você é gerente e guardou o seu código de recuperação, crie aqui uma senha nova."
                textFormat: Text.PlainText
                color: Tema.tintaNo(palette.window)
                font: Tema.letra.corpo
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Nota {
                objectName: "senhaDeOperador"
                visible: esqueci.ultimaMudanca === ""
                text: "A senha de operador é trocada por um gerente da loja."
                Layout.fillWidth: true
            }
            Text {
                objectName: "ultimaMudancaDaEntrada"
                visible: text !== ""
                text: esqueci.ultimaMudanca
                textFormat: Text.PlainText
                color: Tema.tintaNo(palette.window)
                font: Tema.letra.corpo
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Campo {
                id: nome
                objectName: "nomeDeQuemEsqueceu"
                visible: esqueci.ultimaMudanca === ""
                onEditado: {
                    esqueci.cadastroId = ""
                    esqueci.erroGeral = ""
                    for (const campo of [codigo, senhaNova, senhaNova2]) {
                        campo.texto = ""
                        campo.erro = ""
                    }
                }
                tituloInteiro: true
                semAcoesTexto: true
                maximo: 40
                Layout.fillWidth: true
                onConfirmado: codigo.focar()
            }
            Campo {
                id: codigo
                objectName: "codigoDeQuemEsqueceu"
                visible: nome.visible
                rotulo: "Código de recuperação"
                tituloInteiro: true
                // Quem copia do papel confere o que digitou. À vista ou escondido, ele não se copia nem se cola.
                senha: true
                podeVer: true
                maximo: 60
                Layout.fillWidth: true
                onConfirmado: senhaNova.focar()
            }
            Campo {
                id: senhaNova
                objectName: "senhaNovaDeQuemEsqueceu"
                visible: nome.visible
                rotulo: "Nova senha de gerente"
                tituloInteiro: true
                dica: "Pelo menos 4 caracteres"
                senha: true
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: senhaNova2.focar()
            }
            Campo {
                id: senhaNova2
                objectName: "senhaNovaDeQuemEsqueceu2"
                visible: nome.visible
                rotulo: "Repita a senha nova"
                tituloInteiro: true
                senha: true
                maximo: 256
                Layout.fillWidth: true
                onConfirmado: esqueci.entrar(false)
            }
        }
        TextoErro {
            objectName: "erroDoEsqueci"
            text: esqueci.erroGeral
        }
        Progresso {
            id: espera
            objectName: "esperaDoEsqueci"
            visible: esqueci.enviando
            texto: "Conferindo o código… pode levar alguns segundos."
            Layout.fillWidth: true
        }
        Botao {
            objectName: "criarSenhaEEntrar"
            visible: !esqueci.enviando
            text: esqueci.ultimaMudanca !== "" ? "Continuar mesmo assim" : "Criar a senha e entrar"
            Layout.alignment: Qt.AlignRight
            onClicked: esqueci.entrar(esqueci.ultimaMudanca !== "")
        }
    }
}
