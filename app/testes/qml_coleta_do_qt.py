#!/usr/bin/env python3
"""A limpeza de memória do Qt 6.8.3 não derruba o Rustinho (app/cpp/coleta.cpp).

O `coleta.cpp` de verdade é compilado numa biblioteca carregada antes do programa de teste (LD_PRELOAD), como o main.rs
faz antes do QGuiApplication. Ela também imita o computador ocupado: para o programa por 6 ms logo que a primeira limpeza
começa, entre marcar o prazo dela e conferir se ele venceu. Só dorme; quem responde é o relógio de verdade.

1. `pausa`: abrir algo logo depois dessa pausa não derruba. Sem o coleta.cpp, no 6.8.3, cai sempre (SIGSEGV).
2. `despedida`: o que um objeto entrega ao sair (Component.onDestruction) continua inteiro. Com o prazo 0, no 6.8.3, cai.
3. O main.rs chama a preparação sempre (sem `#[cfg]` nem `if`), antes do QGuiApplication e do motor de telas.
4. O prazo que o coleta.cpp dá é de uma hora ou mais: com um prazo curto, bastaria uma pausa um pouco maior. Conferido no
   que ele faz de verdade, compilado como no 6.8.3 (também quando o Qt daqui é outro).

Só Linux (LD_PRELOAD). Uso: RUSTINHO_QMLTESTRUNNER=<...> QMAKE=<...> python3 -I app/testes/qml_coleta_do_qt.py [raiz]
"""
import os
import re
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

RAIZ = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]).resolve()
RUNNER = os.environ.get("RUSTINHO_QMLTESTRUNNER", "/usr/lib/qt6/bin/qmltestrunner")
QMAKE = os.environ.get("QMAKE", "qmake6")

PAUSA = r"""
#include <QtCore/QDeadlineTimer>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <dlfcn.h>
#include <unistd.h>
#ifdef COM_COLETA
#include "rustinho/cpp/coleta.h"
__attribute__((constructor)) static void comeco() { rustinho_preparar_coleta(); }
#endif
bool QDeadlineTimer::hasExpired() const noexcept {
    using F = bool (*)(const QDeadlineTimer *);
    static const F real = reinterpret_cast<F>(dlsym(RTLD_NEXT, "_ZNK14QDeadlineTimer10hasExpiredEv"));
    static bool falta = getenv("PROVA_PAUSA") != nullptr;
    Dl_info q;
    if (falta && dladdr(__builtin_return_address(0), &q) && q.dli_sname && strstr(q.dli_sname, "GCStateMachine10transition")) {
        falta = false;  // a primeira conferência da vida do programa é a do começo da primeira limpeza
        usleep(6000);
        fputs("PAUSA_FEITA\n", stderr);
    }
    return real(this);
}
"""

CENA = """
import QtQuick
import QtTest
Item {
    id: cena
    width: 100; height: 100
    property var vivos: []
    property var recebidos: []
    property int n: 0
    Component { id: peca; QtObject { property var dados; Component.onDestruction: cena.recebidos.push(dados) } }
    function lixo(quanto) { const l = []; for (let i = 0; i < quanto; ++i) l.push({a: i, b: "y" + i, c: [i]}) }
    TestCase {
        name: "Coleta"
        when: windowShown
        function test_pausa() {
            for (let i = 0; i < 20000; ++i)
                cena.vivos.push({a: i, b: "x" + i, c: [i]})
            for (let i = 0; i < 400; ++i) {
                cena.lixo(300)
                const o = Qt.createQmlObject('import QtQuick; Item { property int ordem: ' + i + '; property string nome: "x' + i + '" }', cena)
                compare(o.nome, "x" + i)
                o.destroy()
            }
        }
        function test_despedida() {
            for (let v = 0; v < 150; ++v) {
                for (let i = 0; i < 40; ++i) {
                    const n = ++cena.n
                    peca.createObject(null, {dados: {id: n, dentro: {nome: "peca " + n, lista: [n, {fundo: "f" + n}]}}})
                }
                cena.lixo(6000)
                wait(1)
            }
            verify(cena.recebidos.length > 100, "nada foi recolhido")
            for (const d of cena.recebidos)
                compare([d.dentro.nome, d.dentro.lista[1].fundo], ["peca " + d.id, "f" + d.id])
        }
    }
}
"""


def qt(chave):
    return subprocess.run([QMAKE, "-query", chave], check=True, capture_output=True, text=True).stdout.strip()


def so_o_codigo(rust):
    """O texto sem comentários nem o miolo dos textos entre aspas."""
    r = re.sub(r'//[^\n]*|/\*.*?\*/|b?r(#*)".*?"\1|b?"(?:\\.|[^"\\])*"|b?\'(?:\\.[^\']*|[^\'\\])\'',
               lambda m: " " if m[0].startswith("/") else '""', rust, flags=re.S)
    assert '"' not in r.replace('""', ""), "não deu para separar os textos do main.rs"
    return r


def comandos_do_main(rust):
    """Os comandos do corpo do `fn main`, na ordem, cada um com os atributos (`#[...]`) e o bloco dele."""
    achados = [m for m in re.finditer(r"([^;{}]*)\bfn main\(\)[^{]*\{", rust)]
    if len(achados) != 1 or "cfg" in achados[0][1]:
        return []
    comandos, atual, fundo = [], "", 0
    for letra in rust[achados[0].end():]:
        fundo += (letra in "{([") - (letra in "})]")
        if fundo < 0:
            return comandos + [atual.strip()]
        atual += letra
        if fundo == 0 and letra in ";}":
            comandos.append(atual.strip())
            atual = ""
    return []


def ordem_no_main():
    comandos = comandos_do_main(so_o_codigo((RAIZ / "app/src/main.rs").read_text(encoding="utf-8")))
    # O comando inteiro, sozinho: um `#[cfg]` em cima, um `if` em volta ou um `return` na frente mudam o texto dele.
    chamada = [i for i, c in enumerate(comandos) if c == "ponte::qobject::rustinho_preparar_coleta();"]
    # O aplicativo, o motor das telas e o motor do aviso do cartão que não terminou, ao fechar (`aviso_do_cartao`).
    motores = [(i, m) for i, c in enumerate(comandos)
               for m in re.findall(r"\b(QGuiApplication|QQmlApplicationEngine)::new\(\)", c)]
    return (len(chamada) == 1 and [m for _, m in motores] == ["QGuiApplication"] + ["QQmlApplicationEngine"] * 2
            and chamada[0] < motores[0][0])


PRAZO = """
#include "rustinho/cpp/coleta.h"
#include <QtCore/QByteArray>
#include <cstdio>
#undef QT_VERSION
#define QT_VERSION QT_VERSION_CHECK(6, 8, 3)
#include "rustinho/cpp/coleta.cpp"
int main() { rustinho_preparar_coleta(); std::puts(qgetenv("QV4_GC_TIMELIMIT").constData()); }
"""


def prazo_dado(tmp, inc, lib):
    """Quantos milissegundos o coleta.cpp deixa a limpeza levar no 6.8.3 (0 se não diz nada)."""
    (tmp / "prazo.cpp").write_text(PRAZO, encoding="utf-8")
    subprocess.run(["c++", "-std=c++17", "-w", "-fPIC", str(tmp / "prazo.cpp"), "-I", str(tmp), "-I", inc, "-I", inc + "/QtCore",
                    "-o", str(tmp / "prazo"), "-L", lib, "-Wl,-rpath," + lib, "-lQt6Core"], check=True, timeout=150)
    env = {k: v for k, v in os.environ.items() if k != "QV4_GC_TIMELIMIT"}
    dito = subprocess.run([str(tmp / "prazo")], env=env, check=True, capture_output=True, text=True, timeout=30).stdout.strip()
    return int(dito) if dito.isdigit() else 0


def principal():
    erros = [] if ordem_no_main() else ["o main.rs não prepara a limpeza sempre, antes do QGuiApplication"]
    coleta = RAIZ / "app/cpp/coleta.cpp"
    with TemporaryDirectory(prefix="coleta-") as tmp:
        tmp = Path(tmp)
        (tmp / "rustinho").symlink_to(RAIZ / "app")
        (tmp / "pausa.cpp").write_text(PAUSA, encoding="utf-8")
        (tmp / "tst_coleta.qml").write_text(CENA, encoding="utf-8")
        inc, lib = qt("QT_INSTALL_HEADERS"), qt("QT_INSTALL_LIBS")
        com = ["-DCOM_COLETA", str(coleta)] if coleta.is_file() else []
        prazo = prazo_dado(tmp, inc, lib) if com else 0
        if not 3600000 <= prazo < 2**31:  # o Qt lê um inteiro de 32 bits
            erros.append(f"o coleta.cpp dá {prazo} ms à limpeza do Qt 6.8.3; tem de ser uma hora ou mais")
        subprocess.run(["c++", "-std=c++17", "-O1", "-w", "-fPIC", "-shared", *com, str(tmp / "pausa.cpp"), "-I", str(tmp), "-I", inc,
                        "-I", inc + "/QtCore", "-o", str(tmp / "pausa.so"), "-L", lib, "-lQt6Core", "-ldl"], check=True, timeout=150)
        for caso in ("pausa", "despedida"):
            env = dict(os.environ, LD_PRELOAD=str(tmp / "pausa.so"), QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software",
                       QTEST_DISABLE_STACK_DUMP="1", QT_FORCE_STDERR_LOGGING="1")
            env.pop("QV4_GC_TIMELIMIT", None)
            if caso == "pausa":
                env["PROVA_PAUSA"] = "1"
            r = subprocess.run([RUNNER, "-input", str(tmp / "tst_coleta.qml"), "Coleta::test_" + caso], env=env, timeout=240,
                               stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
            print(r.stdout, end="")
            if r.returncode or not re.search(r"^Totals: \d+ passed, 0 failed, 0 skipped", r.stdout, re.M):
                erros.append(f"{caso}: o programa caiu ou reprovou (código {r.returncode})")
            elif caso == "pausa" and "PAUSA_FEITA" not in r.stdout:
                erros.append("pausa: a pausa não aconteceu; a prova não vale")
    print("REPROVADO:\n  " + "\n  ".join(erros) if erros else "CERTO: a limpeza do Qt não derruba o programa")
    return 1 if erros else 0


if __name__ == "__main__":
    sys.exit(principal())
