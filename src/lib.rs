//! Transmisión y streaming en tiempo real de muestras I/Q sobre red local para GNU Radio y clientes SDR remotos.
//!
//! Soporta:
//! 1. Streaming GNU Radio via TCP (servidor local para bloque TCP Source) o UDP (emisor para bloque UDP Source) en formatos fc32 y sc16.
//! 2. Servidor emulador RTL-TCP (puerto 1234) para clientes como SDR#, GQRX, SDR++, WebSDR o GNU Radio rtl_tcp source.


pub mod controller;
pub mod gnuradio;
pub mod rtl_tcp;

pub use controller::{NetworkStreamHandle, NetworkStreamStats, NetworkTxController};
pub use gnuradio::{GnuRadioFormat, GnuRadioProtocol};
pub use rtl_tcp::R820T_GAINS_TENTHS_DB;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gnuradio_formats() {
        assert_eq!(GnuRadioFormat::Fc32.bytes_per_sample(), 8);
        assert_eq!(GnuRadioFormat::Sc16.bytes_per_sample(), 4);
    }

    #[test]
    fn test_network_controller_default() {
        let mut controller = NetworkTxController::new();
        assert!(!controller.is_running());
        let stats = controller.get_stats();
        assert_eq!(stats.bytes_sent, 0);
        assert!(!stats.is_running);
        controller.stop();
        assert!(!controller.is_running());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn test_gnuradio_udp_stream_lifecycle() {
        let mut controller = NetworkTxController::new();
        let samples = vec![(0.5f32, -0.5f32); 1024];
        let res = controller.start_gnuradio_stream(
            samples,
            48_000,
            GnuRadioProtocol::UdpSender,
            GnuRadioFormat::Fc32,
            "127.0.0.1".to_string(),
            15999, // Puerto alto para test
            false,
        );
        assert!(res.is_ok());
        assert!(controller.is_running());
        controller.stop();
        assert!(!controller.is_running());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn test_rtl_tcp_server_lifecycle() {
        let mut controller = NetworkTxController::new();
        let samples = vec![(0.1f32, 0.2f32); 512];
        let res = controller.start_rtl_tcp_server(
            samples,
            250_000,
            "127.0.0.1".to_string(),
            15998, // Puerto alto para test
            true,
            true,
            0.0,
        );
        assert!(res.is_ok());
        assert!(controller.is_running());
        controller.retrigger();
        controller.set_loop(false);
        controller.set_simulate_hardware(false);
        controller.set_tx_attenuation(-20.0);
        let stats = controller.get_stats();
        assert!(stats.is_running);
        controller.stop();
        assert!(!controller.is_running());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn test_rtl_tcp_gain_commands_by_index_and_direct() {
        use std::io::{Read, Write};
        use std::net::TcpStream;
        use std::time::Duration;

        let mut controller = NetworkTxController::new();
        let samples = vec![(0.1f32, 0.2f32); 1024];
        let test_port = 15997;

        let res = controller.start_rtl_tcp_server(
            samples,
            250_000,
            "127.0.0.1".to_string(),
            test_port,
            true,
            true,
            0.0,
        );
        assert!(res.is_ok());
        std::thread::sleep(Duration::from_millis(50));

        // Conectar como cliente SDR# / SDR++
        let mut client = TcpStream::connect(format!("127.0.0.1:{}", test_port)).expect("Fallo conectando al servidor RTL-TCP");
        client.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
        client.set_nodelay(true).unwrap();

        let wait_gain = |target: f32| -> f32 {
            for _ in 0..50 {
                let stats = controller.get_stats();
                if (stats.client_gain_db - target).abs() < 0.05 {
                    return stats.client_gain_db;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            controller.get_stats().client_gain_db
        };

        // 1. Validar encabezado RTL0
        let mut header = [0u8; 12];
        client.read_exact(&mut header).expect("Fallo leyendo encabezado RTL0");
        assert_eq!(&header[0..4], b"RTL0");
        let tuner_type = u32::from_be_bytes([header[4], header[5], header[6], header[7]]);
        let gains_count = u32::from_be_bytes([header[8], header[9], header[10], header[11]]);
        assert_eq!(tuner_type, 5, "Tuner debe ser R820T (5)");
        assert_eq!(gains_count, 29, "Debe reportar 29 ganancias de tuner");

        // 2. Enviar comando 0x0D (SET_TUNER_GAIN_BY_INDEX) con índice 0 (0.0 dB)
        let mut cmd_idx0 = [0u8; 5];
        cmd_idx0[0] = 0x0D;
        cmd_idx0[1..5].copy_from_slice(&0u32.to_be_bytes());
        client.write_all(&cmd_idx0).unwrap();
        let gain0 = wait_gain(0.0);
        assert!((gain0 - 0.0).abs() < 0.05, "Ganancia debería ser 0.0 dB, fue {}", gain0);

        // 3. Enviar comando 0x0D con índice 16 (29.7 dB)
        let mut cmd_idx16 = [0u8; 5];
        cmd_idx16[0] = 0x0D;
        cmd_idx16[1..5].copy_from_slice(&16u32.to_be_bytes());
        client.write_all(&cmd_idx16).unwrap();
        let gain16 = wait_gain(29.7);
        assert!((gain16 - 29.7).abs() < 0.05, "Ganancia debería ser 29.7 dB, fue {}", gain16);

        // 4. Enviar comando 0x0D con índice 28 (49.6 dB - máximo)
        let mut cmd_idx28 = [0u8; 5];
        cmd_idx28[0] = 0x0D;
        cmd_idx28[1..5].copy_from_slice(&28u32.to_be_bytes());
        client.write_all(&cmd_idx28).unwrap();
        let gain28 = wait_gain(49.6);
        assert!((gain28 - 49.6).abs() < 0.05, "Ganancia debería ser 49.6 dB, fue {}", gain28);

        // 5. Enviar comando 0x04 (SET_GAIN directo en décimas de dB) con 386 (38.6 dB)
        let mut cmd_direct = [0u8; 5];
        cmd_direct[0] = 0x04;
        cmd_direct[1..5].copy_from_slice(&386u32.to_be_bytes());
        client.write_all(&cmd_direct).unwrap();
        let gain_direct = wait_gain(38.6);
        assert!((gain_direct - 38.6).abs() < 0.05, "Ganancia debería ser 38.6 dB, fue {}", gain_direct);

        // 6. Enviar múltiples comandos juntos (pipelined) en un solo paquete TCP
        let mut batched = Vec::new();
        // Cmd 0x01: Set Freq 144.5 MHz
        batched.push(0x01);
        batched.extend_from_slice(&144_500_000u32.to_be_bytes());
        // Cmd 0x0D: Set gain index 21 (38.6 dB)
        batched.push(0x0D);
        batched.extend_from_slice(&21u32.to_be_bytes());
        client.write_all(&batched).unwrap();
        let gain_batched = wait_gain(38.6);
        assert!((gain_batched - 38.6).abs() < 0.05, "Ganancia de comando por lote debería ser 38.6 dB, fue {}", gain_batched);

        controller.stop();
        assert!(!controller.is_running());
    }
}
