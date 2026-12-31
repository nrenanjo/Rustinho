//! Compatibilidade dos canais públicos de rede e convite na BT3.
mod bancada;
#[path = "bancada/bt3.rs"]
mod bt3;
use rustinho_nucleo::troca::protocolo4::canal;

#[test]
fn canais_tcp_continuam_send_e_sync() {
    fn conferir<T: Send + Sync>() {}
    conferir::<canal::CanalAutenticadoCliente>();
    conferir::<canal::CanalAutenticadoServidor>();
    conferir::<canal::CanalIngressoCliente>();
    conferir::<canal::CanalIngressoServidor>();
}
