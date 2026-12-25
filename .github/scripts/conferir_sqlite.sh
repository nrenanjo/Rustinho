#!/usr/bin/env bash
# O programa do pacote tem de levar o SQLite sem o contador de memória (`.cargo/config.toml`). O próprio SQLite escreve
# dentro do programa as opções com que foi montado, cada uma terminada por um byte zero (um texto do Rustinho com o mesmo
# nome não tem esse fim, e não conta). Uso: conferir_sqlite.sh <o executável>
#
# O grep diz três coisas diferentes: 0 = achou, 1 = leu tudo e não achou, 2 ou mais = não leu. Só o 0 aprova.
set -u
programa=${1:?uso: conferir_sqlite.sh <executável>}
LC_ALL=C grep -a -q -P -e 'DEFAULT_MEMSTATUS=0\x00' -- "$programa"
achou=$?
case "$achou" in
    0) echo "SQLite do programa: sem o contador de memória" ;;
    1) echo "::error::o SQLite do programa foi montado sem a opção do .cargo/config.toml (contador de memória ligado)"; exit 1 ;;
    *) echo "::error::não deu para conferir o SQLite do programa (grep $achou)"; exit 1 ;;
esac
