//! Servidor/emulador binario compatible con `rtl_tcp`.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Mutex};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

#[cfg(not(target_arch = "wasm32"))]
use crate::controller::NetworkStreamHandle;
use crate::controller::NetworkTxController;

/// Generador de números pseudoaleatorios ultrarrápido y ligero para ruido AWGN
#[derive(Debug, Clone)]
struct FastRng(u64);

impl FastRng {
    fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x853c49e6748fea9b } else { seed })
    }

    fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 32) as u32
    }

    fn next_f32(&mut self) -> f32 {
        (self.next_u32() as f32) / (u32::MAX as f32)
    }

    fn next_gaussian(&mut self) -> (f32, f32) {
        let u1 = self.next_f32().max(1e-7);
        let u2 = self.next_f32();
        let r = (-2.0 * u1.ln()).sqrt();
        let theta = 2.0 * std::f32::consts::PI * u2;
        (r * theta.cos(), r * theta.sin())
    }
}

/// Valores de ganancia discreta soportados por el sintonizador R820T/R820T2 en décimas de dB.
/// Coincide con la lista exacta de librtlsdr, SDR# y SDR++:
/// 0.0, 0.9, 1.4, 2.7, 3.7, 7.7, 8.7, 12.5, 14.4, 15.7, 16.6, 19.7, 20.7, 22.9, 25.4, 28.0, 29.7, 32.8, 33.8, 36.4, 37.2, 38.6, 40.2, 42.1, 43.4, 43.9, 44.5, 48.0, 49.6 dB.
pub const R820T_GAINS_TENTHS_DB: [u32; 29] = [
    0, 9, 14, 27, 37, 77, 87, 125, 144, 157, 166, 197, 207, 229, 254, 280, 297, 328, 338, 364,
    372, 386, 402, 421, 434, 439, 445, 480, 496,
];

/// Estructura interna para gestionar clientes RTL-TCP con buffer de recepción acumulativo
#[derive(Debug)]
struct ActiveRtlClient {
    stream: std::net::TcpStream,
    rx_buf: Vec<u8>,
}

impl NetworkTxController {
    /// Inicia el servidor emulador RTL-TCP (puerto estándar 1234)
    #[cfg(not(target_arch = "wasm32"))]
    pub fn start_rtl_tcp_server(
        &mut self,
        samples: Vec<(f32, f32)>,
        sample_rate: u32,
        host: String,
        port: u16,
        continuous_loop: bool,
        simulate_hardware: bool,
        tx_attenuation_db: f32,
    ) -> Result<(), String> {
        self.stop();

        if samples.is_empty() {
            return Err("No hay muestras I/Q para transmitir.".to_string());
        }
        if sample_rate == 0 {
            return Err("Tasa de muestreo inválida (0 Hz).".to_string());
        }

        let stop_signal = Arc::new(AtomicBool::new(false));
        let bytes_sent = Arc::new(AtomicU64::new(0));
        let clients_connected = Arc::new(Mutex::new(0));
        let status = Arc::new(Mutex::new("Iniciando servidor RTL-TCP...".to_string()));

        let bind_addr = format!("{}:{}", host, port);
        let listener = std::net::TcpListener::bind(&bind_addr)
            .map_err(|e| format!("Error enlazando servidor RTL-TCP en {}: {}", bind_addr, e))?;
        listener.set_nonblocking(true)
            .map_err(|e| format!("Error configurando nonblocking: {}", e))?;

        *status.lock().unwrap() = format!("Servidor RTL-TCP listo en {}. Esperando cliente (SDR#, GQRX, SDR++, etc.)...", bind_addr);

        let loop_signal = Arc::new(AtomicBool::new(continuous_loop));
        let retrigger_requested = Arc::new(AtomicBool::new(false));
        let simulate_hardware_atom = Arc::new(AtomicBool::new(simulate_hardware));
        let tx_attenuation_bits = Arc::new(AtomicU32::new(tx_attenuation_db.to_bits()));
        let client_gain_tenths = Arc::new(AtomicU32::new(297)); // 29.7 dB por defecto
        let client_sample_rate = Arc::new(AtomicU32::new(sample_rate));
        let is_playing_signal = Arc::new(AtomicBool::new(true));

        let handle = NetworkStreamHandle {
            stop_signal: stop_signal.clone(),
            bytes_sent: bytes_sent.clone(),
            clients_connected: clients_connected.clone(),
            start_time: Instant::now(),
            status: status.clone(),
            loop_signal: loop_signal.clone(),
            retrigger_requested: retrigger_requested.clone(),
            simulate_hardware: simulate_hardware_atom.clone(),
            tx_attenuation_bits: tx_attenuation_bits.clone(),
            client_gain_tenths: client_gain_tenths.clone(),
            client_sample_rate: client_sample_rate.clone(),
            is_playing_signal: is_playing_signal.clone(),
        };

        std::thread::spawn(move || {
            use std::io::{Read, Write};

            let chunk_samples = 8192; // 16384 bytes por paquete RTL
            let bytes_per_chunk = chunk_samples * 2;

            let mut active_clients: Vec<ActiveRtlClient> = Vec::new();
            let mut sample_cursor: usize = 0;
            let mut rng = FastRng::new(123456789);

            // Encabezado dongle RTL0 estándar:
            // "RTL0" (4 bytes) + Tuner Type R820T (5, uint32_be) + Tuner Gains Count (29, uint32_be)
            let mut rtl0_header = [0u8; 12];
            rtl0_header[0..4].copy_from_slice(b"RTL0");
            rtl0_header[4..8].copy_from_slice(&5u32.to_be_bytes());
            rtl0_header[8..12].copy_from_slice(&29u32.to_be_bytes());

            let mut next_deadline = Instant::now();
            while !stop_signal.load(Ordering::Relaxed) {

                // 1. Aceptar clientes
                match listener.accept() {
                    Ok((mut stream, addr)) => {
                        let _ = stream.set_nodelay(true);
                        // Enviar encabezado dongle RTL0 requerido por los clientes SDR
                        if stream.write_all(&rtl0_header).is_ok() {
                            let _ = stream.set_nonblocking(true);
                            active_clients.push(ActiveRtlClient {
                                stream,
                                rx_buf: Vec::with_capacity(64),
                            });
                            if let Ok(mut c) = clients_connected.lock() {
                                *c = active_clients.len();
                            }
                            if let Ok(mut s) = status.lock() {
                                *s = format!("Cliente SDR conectado desde {}. Transmitiendo señal...", addr);
                            }
                        }
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(_) => {}
                }

                // 2. Procesar comandos entrantes con buffer acumulativo (5 bytes: 1 byte cmd + 4 bytes param BE)
                for client in &mut active_clients {
                    let mut temp = [0u8; 128];
                    loop {
                        match client.stream.read(&mut temp) {
                            Ok(0) => break,
                            Ok(n) => {
                                client.rx_buf.extend_from_slice(&temp[..n]);
                            }
                            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                            Err(_) => break,
                        }
                    }

                    while client.rx_buf.len() >= 5 {
                        let cmd_id = client.rx_buf[0];
                        let param = u32::from_be_bytes([
                            client.rx_buf[1],
                            client.rx_buf[2],
                            client.rx_buf[3],
                            client.rx_buf[4],
                        ]);
                        client.rx_buf.drain(..5);

                        match cmd_id {
                            0x01 => {
                                if let Ok(mut s) = status.lock() {
                                    *s = format!("Cliente sintonizó frecuencia central: {:.3} MHz", param as f64 / 1_000_000.0);
                                }
                            }
                            0x02 => {
                                client_sample_rate.store(param, Ordering::Relaxed);
                                if let Ok(mut s) = status.lock() {
                                    *s = format!("Cliente configuró sample rate: {} Sps", param);
                                }
                            }
                            0x03 => {
                                // SET_GAIN_MODE: 0 = Auto / Tuner AGC, 1 = Manual
                                if param == 0 {
                                    client_gain_tenths.store(297, Ordering::Relaxed);
                                }
                                if let Ok(mut s) = status.lock() {
                                    *s = format!("Cliente modo ganancia: {}", if param == 0 { "AGC (Automático, 29.7 dB)" } else { "Manual" });
                                }
                            }
                            0x04 => {
                                // SET_GAIN: ganancia en décimas de dB directa (ej. 297 = 29.7 dB)
                                let tenths = param.min(496);
                                client_gain_tenths.store(tenths, Ordering::Relaxed);
                                if let Ok(mut s) = status.lock() {
                                    *s = format!("Cliente configuró ganancia RF: {:.1} dB", tenths as f32 / 10.0);
                                }
                            }
                            0x05 => {
                                if let Ok(mut s) = status.lock() {
                                    *s = format!("Cliente corrección PPM: {}", param as i32);
                                }
                            }
                            0x08 => {
                                // SET_AGC_MODE: 1 = RTL AGC activado
                                if param != 0 {
                                    client_gain_tenths.store(297, Ordering::Relaxed);
                                }
                                if let Ok(mut s) = status.lock() {
                                    *s = format!("Cliente RTL AGC: {}", if param != 0 { "Activado" } else { "Desactivado" });
                                }
                            }
                            0x0D => {
                                // SET_TUNER_GAIN_BY_INDEX: índice 0..28 en tabla de ganancias del R820T
                                // Enviado comúnmente por SDR# y SDR++
                                let idx = (param as usize).min(R820T_GAINS_TENTHS_DB.len() - 1);
                                let tenths = R820T_GAINS_TENTHS_DB[idx];
                                client_gain_tenths.store(tenths, Ordering::Relaxed);
                                if let Ok(mut s) = status.lock() {
                                    *s = format!(
                                        "Cliente configuró ganancia RF (paso {}/{}): {:.1} dB",
                                        idx + 1,
                                        R820T_GAINS_TENTHS_DB.len(),
                                        tenths as f32 / 10.0
                                    );
                                }
                            }
                            _ => {}
                        }
                    }
                }

                // 3. Chequeo de retrigger manual
                if retrigger_requested.swap(false, Ordering::Relaxed) {
                    sample_cursor = 0;
                    is_playing_signal.store(true, Ordering::Relaxed);
                    if let Ok(mut s) = status.lock() {
                        *s = "Re-transmitiendo señal I/Q desde el inicio...".to_string();
                    }
                }

                // 4. Enviar muestras continuas con pacing
                if !active_clients.is_empty() {
                    let is_sim = simulate_hardware_atom.load(Ordering::Relaxed);
                    let loop_active = loop_signal.load(Ordering::Relaxed);
                    let att_db = f32::from_bits(tx_attenuation_bits.load(Ordering::Relaxed));
                    let tx_scale = 10.0_f32.powf(att_db / 20.0);

                    let gain_tenths = client_gain_tenths.load(Ordering::Relaxed) as f32;
                    let gain_db = (gain_tenths / 10.0).clamp(0.0, 49.6);

                    let (rx_gain_factor, base_noise_std) = if is_sim {
                        // Escala realista en decibelios (dB):
                        // 38.0 dB es el punto dulce de recepción óptima (0 dBFS nominal, rx_factor = 1.0).
                        // Por debajo de 38 dB, la señal se atenúa logarítmicamente (1 dB por cada 1 dB en el slider).
                        let rx_factor = if gain_db < 38.0 {
                            10.0_f32.powf((gain_db - 38.0) / 20.0)
                        } else {
                            1.0_f32
                        };

                        // 1. Piso de ruido intrínseco del ADC RTL2832U de 8 bits:
                        // Garantiza dither continuo de ±1.5 a 2 LSBs, asegurando que el espectro
                        // NUNCA quede plano a -200 dBFS o -135 dBFS en SDR# y SDR++.
                        // Mantiene un piso de ruido natural constante ("grass noise") de ~ -75 a -70 dBFS.
                        let adc_noise_floor = 0.014_f32;

                        // 2. Ruido térmico y de intermodulación RF adicional al acercarse o superar ganancia óptima:
                        let rf_noise_extra = if gain_db > 38.0 {
                            let excess_db = gain_db - 38.0;
                            0.20_f32 * (excess_db / 11.6).powf(1.5)
                        } else if gain_db > 28.0 {
                            0.006_f32 * ((gain_db - 28.0) / 10.0)
                        } else {
                            0.0_f32
                        };

                        let noise_std = adc_noise_floor + rf_noise_extra;
                        (rx_factor, noise_std)
                    } else {
                        (1.0, 0.0)
                    };

                    let mut chunk_buf = Vec::with_capacity(bytes_per_chunk);

                    for _ in 0..chunk_samples {
                        let (raw_i, raw_q) = if sample_cursor < samples.len() {
                            let s = samples[sample_cursor];
                            sample_cursor += 1;
                            (s.0, s.1)
                        } else if loop_active {
                            sample_cursor = 0;
                            let s = samples[sample_cursor];
                            sample_cursor += 1;
                            (s.0, s.1)
                        } else {
                            if is_playing_signal.swap(false, Ordering::Relaxed) {
                                if let Ok(mut s) = status.lock() {
                                    *s = "Señal I/Q finalizada. Transmitiendo piso de ruido base...".to_string();
                                }
                            }
                            (0.0, 0.0)
                        };

                        let is_playing = is_playing_signal.load(Ordering::Relaxed);
                        let (gauss_i, gauss_q) = if is_sim || !is_playing {
                            rng.next_gaussian()
                        } else {
                            (0.0, 0.0)
                        };

                        let out_i = if is_playing {
                            (raw_i * tx_scale * rx_gain_factor) + (gauss_i * base_noise_std)
                        } else {
                            gauss_i * (base_noise_std.max(0.014))
                        };

                        let out_q = if is_playing {
                            (raw_q * tx_scale * rx_gain_factor) + (gauss_q * base_noise_std)
                        } else {
                            gauss_q * (base_noise_std.max(0.014))
                        };

                        let u8_i = ((out_i.clamp(-1.0, 1.0) * 127.5) + 127.5) as u8;
                        let u8_q = ((out_q.clamp(-1.0, 1.0) * 127.5) + 127.5) as u8;
                        chunk_buf.push(u8_i);
                        chunk_buf.push(u8_q);
                    }

                    active_clients.retain_mut(|client| {
                        client.stream.write_all(&chunk_buf).is_ok()
                    });

                    if let Ok(mut c) = clients_connected.lock() {
                        *c = active_clients.len();
                    }
                    bytes_sent.fetch_add(chunk_buf.len() as u64, Ordering::Relaxed);
                }

                // Pacing de reloj monotónico (sin drift acumulado) según la tasa de muestreo activa
                let active_rate = client_sample_rate.load(Ordering::Relaxed).max(10_000);
                let dynamic_chunk_duration_sec = chunk_samples as f64 / active_rate as f64;
                let dynamic_chunk_duration = std::time::Duration::from_secs_f64(dynamic_chunk_duration_sec);

                let now = Instant::now();
                if active_clients.is_empty() {
                    next_deadline = now + dynamic_chunk_duration;
                    std::thread::sleep(dynamic_chunk_duration);
                } else {
                    next_deadline += dynamic_chunk_duration;
                    if next_deadline > now {
                        std::thread::sleep(next_deadline - now);
                    } else if now.duration_since(next_deadline) > std::time::Duration::from_millis(200) {
                        // Evitar ráfagas tras una pausa larga del SO
                        next_deadline = now;
                    }
                }
            }

            stop_signal.store(true, Ordering::Relaxed);
            if let Ok(mut c) = clients_connected.lock() {
                *c = 0;
            }
        });

        self.handle = Some(handle);
        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    pub fn start_rtl_tcp_server(
        &mut self,
        _samples: Vec<(f32, f32)>,
        _sample_rate: u32,
        _host: String,
        _port: u16,
        _continuous_loop: bool,
        _simulate_hardware: bool,
        _tx_attenuation_db: f32,
    ) -> Result<(), String> {
        Err("El servidor RTL-TCP solo está disponible en la versión de escritorio.".to_string())
    }
}
