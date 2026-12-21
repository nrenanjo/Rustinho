import QtQuick

// Cada participante toma uma referência por lista. O Binding pertence
// à lista e sobrevive ao primeiro aviso mesmo se o delegado for destruído.
QtObject {
    property Item origem
    property bool ancestrais: false
    property var retidas: []
    property var aoDestruir: null
    property Component fabrica: Component {
        Binding {
            property int travasDeRolagem: 0
            property: "interactive"
            value: false
            when: false
        }
    }

    function reter(lista) {
        const itens = lista.contentItem.data
        let trava = null
        for (let i = 0; i < itens.length; ++i) {
            if (itens[i] && itens[i].travasDeRolagem !== undefined) {
                trava = itens[i]
                break
            }
        }
        if (!trava) {
            trava = fabrica.createObject(lista.contentItem, {target: lista})
            itens.push(trava)
        }
        retidas.push(trava)
        if (++trava.travasDeRolagem === 1)
            trava.when = true
    }
    onOrigemChanged: {
        if (aoDestruir) {
            Component.destruction.disconnect(aoDestruir)
            aoDestruir()
            aoDestruir = null
        }
        for (let i = origem; i; i = ancestrais ? i.parent : null)
            if (i instanceof Flickable)
                reter(i)
        if (retidas.length) {
            // Quando o delegado desaparece, os dados QML dele podem já ter
            // sido coletados. Guarde só as travas deste gesto na função.
            const travas = retidas
            retidas = []
            aoDestruir = function() {
                for (const trava of travas)
                    if (trava && --trava.travasDeRolagem === 0)
                        trava.when = false
            }
            Component.destruction.connect(aoDestruir)
        }
    }
}
