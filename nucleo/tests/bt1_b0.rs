mod bancada;
use bancada::{Lado, Sistema, SERVICO};
use std::io::{self, Read, Write};
use std::num::NonZeroUsize;

fn conferir_b0(caixas_aprovados: [Sistema; 2]) {
    use io::ErrorKind::{BrokenPipe, NotFound, WouldBlock};
    use Lado::{A, B};

    let mut bancada = bancada::montar(caixas_aprovados).expect("BT1_SIMULADOR_AUSENTE");
    let fragmento = NonZeroUsize::new(2).unwrap();
    let corte = NonZeroUsize::new(5).unwrap();
    let desconhecido = [0; 16];
    for lado in [A, B] {
        assert_eq!(bancada.sistema(lado), caixas_aprovados[lado.indice()]);
        assert_eq!(bancada.descobrir(lado, SERVICO), None);
        assert!(matches!(
            bancada.conectar(lado, SERVICO, fragmento, corte),
            Err(erro) if erro.kind() == NotFound
        ));
    }

    bancada.anunciar(A, SERVICO);
    assert_eq!(bancada.descobrir(A, SERVICO), None, "ignora o rádio local");
    assert_eq!(bancada.descobrir(B, SERVICO), Some(A));
    bancada.anunciar(B, SERVICO);

    for origem in [A, B] {
        assert_eq!(bancada.descobrir(origem, desconhecido), None);
        assert!(matches!(
            bancada.conectar(origem, desconhecido, fragmento, corte),
            Err(erro) if erro.kind() == NotFound
        ));
        assert_eq!(bancada.descobrir(origem, SERVICO), Some(origem.outro()));

        let (mut a, mut b) = bancada.conectar(origem, SERVICO, fragmento, corte).unwrap();
        let mut buf = [0; 8];
        assert_eq!(b.read(&mut buf).unwrap_err().kind(), WouldBlock);
        assert_eq!(a.write(b"abcde+").unwrap(), 2, "BT1_FRAGMENTACAO_ESCRITA");
        assert_eq!(a.write(b"cde+").unwrap(), 2);
        assert_eq!(b.read(&mut buf).unwrap(), 2, "BT1_FRAGMENTACAO_LEITURA");
        assert_eq!(&buf[..2], b"ab");

        b.write_all(b"xyz").unwrap();
        assert_eq!(a.read(&mut buf).unwrap(), 2);
        assert_eq!(&buf[..2], b"xy");

        assert_eq!(a.write(b"e+").unwrap(), 1, "BT1_CORTE_PROGRAMADO");
        assert_eq!(a.write(b"+").unwrap_err().kind(), BrokenPipe);
        assert_eq!(b.write(b"+").unwrap_err().kind(), BrokenPipe);
        let mut resto = Vec::new();
        b.read_to_end(&mut resto).unwrap();
        assert_eq!(resto, b"cde");
        resto.clear();
        a.read_to_end(&mut resto).unwrap();
        assert_eq!(resto, b"z");
        assert_eq!(b.read(&mut buf).unwrap(), 0);
        assert_eq!(a.read(&mut buf).unwrap(), 0);
    }
}

#[test]
fn linux_linux() {
    conferir_b0([Sistema::Linux, Sistema::Linux]);
}

#[test]
fn windows_windows() {
    conferir_b0([Sistema::Windows, Sistema::Windows]);
}

#[test]
fn linux_windows() {
    conferir_b0([Sistema::Linux, Sistema::Windows]);
}
