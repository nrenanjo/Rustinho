#!/usr/bin/env python3
"""024. Um programa de teste que cai no meio reprova: a queda numa escala não some atrás do "passou" da outra.

O que trava também reprova, e mostra até onde foi. O que só demora, porque o computador está ocupado, e continua andando,
vai até o fim: o limite é o tempo sem nenhuma linha nova. E o que escreve sem parar, sem nunca acabar, é encerrado pelo total.

Uso: python3 -I app/testes/estatico_bancada024.py [raiz]
"""
import contextlib
import io
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
sys.path.insert(0, str(raiz / "app/testes/bancada024"))
import bancada  # noqa: E402

with TemporaryDirectory(prefix="rustinho-024-") as tmp:
    falso = Path(tmp) / "qmltestrunner"
    falso.write_text('#!/bin/sh\n[ "$QT_SCALE_FACTOR" = 1 ] && kill -SEGV $$\necho "Totals: 1 passed, 0 failed, 0 skipped"\n', encoding="utf-8")
    falso.chmod(0o755)
    os.environ["RUSTINHO_QMLTESTRUNNER"] = str(falso)
    codigos = [bancada.rodar(raiz, "", escala=e) for e in ("1", "1.5")]
    # Anda devagar: 6 s ao todo, uma linha a cada meio segundo, com 5 s de limite sem linha nova.
    falso.write_text('#!/bin/sh\nfor i in 1 2 3 4 5 6 7 8 9 10 11 12; do echo "PASS : $i"; sleep 0.5; done\n'
                     'echo "Totals: 12 passed, 0 failed, 0 skipped"\n', encoding="utf-8")
    devagar = bancada.rodar(raiz, "", tempo=5)
    falso.write_text('#!/bin/sh\necho "PASS : ate aqui"\nexec sleep 60\n', encoding="utf-8")
    saida = io.StringIO()
    with contextlib.redirect_stdout(saida):
        travado = bancada.rodar(raiz, "", tempo=5)
    falso.write_text('#!/bin/sh\nfor i in $(seq 300); do echo "PASS : de novo"; sleep 0.2; done\n'
                     'echo "Totals: 1 passed, 0 failed, 0 skipped"\n', encoding="utf-8")
    sem_fim = io.StringIO()
    with contextlib.redirect_stdout(sem_fim):
        eterno = bancada.rodar(raiz, "", tempo=5, total=4)
    # As ajudas da bancada entram na cena uma vez cada, e a que a cena já tem fica com a dela: repetida, o QML não abre.
    falso.write_text('#!/bin/sh\nfor f in passar assentar quadros; do [ $(grep -c "function $f(" "$4") = 1 ] || exit 3; done\n'
                     'echo "Totals: 1 passed, 0 failed, 0 skipped"\n', encoding="utf-8")
    ajudas = [bancada.rodar(raiz, "TestCase {\n    when: windowShown\n" + dela + "}\n")
              for dela in ("", "    function assentar(b) {}\n", "    function passar(l, i) {}\n    function quadros() {}\n")]
if max(codigos) == 0 or codigos[1] != 0:
    raise SystemExit(f"REPROVADO: QUEDA_ESCONDIDA {codigos}")
if devagar != 0:
    raise SystemExit("REPROVADO: DEMORA_VIROU_FALHA")
if travado == 0 or "ate aqui" not in saida.getvalue() or "travou" not in saida.getvalue():
    raise SystemExit("REPROVADO: TRAVA_ESCONDIDA " + saida.getvalue())
if ajudas != [0, 0, 0]:
    raise SystemExit(f"REPROVADO: AJUDA_REPETIDA_OU_FALTANDO {ajudas}")
if eterno == 0 or "não acabou" not in sem_fim.getvalue():
    raise SystemExit("REPROVADO: SEM_FIM")
print("APROVADO: a queda, a trava e o que não acaba nunca reprovam; a demora, não.")
