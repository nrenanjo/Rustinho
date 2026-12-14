import QtQuick
import QtQuick.Dialogs
import QtCore
import rustinho

// T024 (016, D17, D18, D31): o "Print" do código de recuperação.
// - O diálogo de salvar do sistema abre ANTES de qualquer desenho; o cartão só é desenhado e gravado depois da
//   escolha (a ponte faz as duas coisas de uma vez). Cancelar não grava nada, não avisa e não fecha a janelinha.
// - Sugestão: a pasta Imagens e o nome `Rustinho-<AAAA-MM-DD>.png` (sem a loja e sem a palavra "código").
// - O destino passa pelos avisos (D31): a pasta das cópias recusa e o diálogo abre de novo; nuvem ou rede pergunta,
//   com "Escolher outro lugar" (principal) e "Salvar aqui mesmo assim".
// - Os dados do cartão ficam aqui só até o fim da escolha (salvou, cancelou, deu erro ou a janelinha fechou).
// - No build de teste, a opção dos destinos de teste responde no lugar do diálogo (S-13); no programa da loja a
//   ponte devolve sempre "" e o diálogo de verdade abre.
Item {
    id: printDoCodigo
    visible: false

    property string dados: ""
    property string nome: "Rustinho.png"
    // Revisão 36, R1: o despejo dos testes diz se o diálogo de salvar está aberto (o P7 confere no programa da loja).
    readonly property bool dialogoAberto: dialogoSalvar.visible

    readonly property string fraseDasCopias: "Esta é a pasta das cópias de segurança. Guardar o código junto delas "
                                             + "tira a proteção das cópias. Escolha outro lugar."
    readonly property string fraseDaNuvem: "Esta pasta é copiada para a internet (ou para outro computador). Quem "
                                           + "entrar lá vê o código."
    readonly property string fraseSalvo: "Imagem salva. Leve este arquivo para fora deste computador."

    // `dadosDoCartao`: o JSON {codigo, matriz, loja, computador, geradoEm}.
    function comecar(dadosDoCartao, geradoEm) {
        dados = dadosDoCartao
        nome = Sistema.nome_do_print(geradoEm)
        escolher()
    }

    function limpar() {
        dados = ""
    }

    function escolher() {
        if (dados === "")
            return
        const teste = Sistema.destino_de_teste_do_print()
        if (teste === "cancelar") {
            limpar()
            return
        }
        if (teste !== "") {
            salvar(teste, false)
            return
        }
        const imagens = StandardPaths.standardLocations(StandardPaths.PicturesLocation)
        const pasta = imagens.length > 0 ? imagens[0] : StandardPaths.standardLocations(StandardPaths.HomeLocation)[0]
        dialogoSalvar.currentFolder = pasta
        dialogoSalvar.selectedFile = pasta + "/" + nome
        dialogoSalvar.open()
    }

    function salvar(endereco, mesmoAssim) {
        if (dados === "")
            return
        let r
        try {
            r = JSON.parse(Sistema.salvar_cartao_do_codigo(endereco, dados, mesmoAssim))
        } catch (e) {
            r = { situacao: "erro", erro: "Não deu para montar a imagem. O código continua na tela: anote no papel." }
        }
        if (r.situacao === "salvo") {
            limpar()
            janela.avisar(fraseSalvo, "ok")
        } else if (r.situacao === "copias") {
            janela.avisar(fraseDasCopias, "erro")
            escolher()
        } else if (r.situacao === "outro_lugar") {
            // Revisão 32, achado 5 (contrato §9 "Depois"): não gravou aí; avisa e o diálogo abre de novo.
            janela.avisar(r.erro, "erro")
            escolher()
        } else if (r.situacao === "nuvem") {
            janela.confirmarComOutro("Salvar nesta pasta?", fraseDaNuvem, "Salvar aqui mesmo assim",
                                     () => salvar(endereco, true), "Escolher outro lugar", () => escolher(),
                                     () => limpar())
        } else {
            limpar()
            janela.avisar(r.erro || "Não deu para montar a imagem. O código continua na tela: anote no papel.", "erro")
        }
    }

    FileDialog {
        id: dialogoSalvar
        objectName: "dialogoSalvarPrint"
        title: "Salvar a imagem"
        fileMode: FileDialog.SaveFile
        defaultSuffix: "png"
        nameFilters: ["Imagem PNG (*.png)"]
        onAccepted: printDoCodigo.salvar(selectedFile.toString(), false)
        onRejected: printDoCodigo.limpar()
    }
}
