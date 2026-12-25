#!/usr/bin/env bash
# 016 (revisão 36, R4; R2.8, ressalva R6 do código): o programa da loja não pode ter o modo de teste, que só existe no
# build de teste (`--features build-de-teste`). Uso: guarda_modo_de_teste.sh <o executável do pacote>
#
# Antes, o executável passava pelo `strings` e um `grep -c ... || true` contava os nomes: se o `strings` faltasse ou não
# lesse o arquivo, a conta dava 0 e a guarda aprovava. Aqui o grep lê o executável direto e diz três coisas diferentes:
# 0 = achou, 1 = leu tudo e não achou, 2 ou mais = não leu. Só o 1 aprova. E, para um arquivo vazio ou trocado não
# passar, uma frase que todo Rustinho tem precisa estar lá.
set -u
programa=${1:?uso: guarda_modo_de_teste.sh <executável>}

procurar() {
    LC_ALL=C grep -a -q -E -e "$1" -- "$programa"
    echo $?
}

frase=$(procurar 'Toque em Print de novo')
if [ "$frase" != 0 ]; then
    echo "modo de teste no programa: não deu para conferir (a frase de todo Rustinho não foi achada: grep $frase)"
    exit 1
fi
teste=$(procurar 'teste-cartao-codigo|teste-destino-salvar|RUSTINHO_TESTE_PRINT')
case "$teste" in
    1) echo "modo de teste no programa: não tem (o executável foi lido inteiro)" ;;
    0) echo "modo de teste no programa: TEM (este pacote não pode sair)"; exit 1 ;;
    *) echo "modo de teste no programa: não deu para conferir (grep $teste)"; exit 1 ;;
esac
