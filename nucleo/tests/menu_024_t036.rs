//! 024 T036: a função do menu chama-se "Oficina" (o papel continua "OS"). Quem já a tinha fixada continua com ela fixada.

use rustinho_nucleo::banco::Banco;
use rustinho_nucleo::{menu, usuarios};

#[test]
fn t036_oficina_no_menu_e_as_fixadas_continuam() {
    let b = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap();
    // Fixada na versão de antes, quando se chamava "Ordens de serviço": o banco guarda o id, não o nome.
    b.conn
        .execute("INSERT INTO menu_uso (usuario_id, item, usos, fixo) VALUES (?1, 'oficina', 3, 1)", [&ana.id])
        .unwrap();
    let m = menu::menu(&b.conn, &ana.id).unwrap();
    assert_eq!(m.fixadas, 1, "a fixada de antes continua");
    let primeira = &m.todos[0];
    assert_eq!((primeira.id.as_str(), primeira.titulo.as_str(), primeira.fixo), ("oficina", "Oficina", true));
    assert_eq!(primeira.letra, "O");
    assert!(m.todos.iter().all(|i| i.titulo != "Ordens de serviço"), "só um nome");
}
