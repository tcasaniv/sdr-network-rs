//! Streaming I/Q para GNU Radio (TCP Server y UDP Sender).

#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Mutex};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

#[cfg(not(target_arch = "wasm32"))]
use crate::controller::NetworkStreamHandle;
use crate::controller::NetworkTxController;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GnuRadioProtocol {
    #[default]
    TcpServer,
    UdpSender,
}

impl GnuRadioProtocol {
    pub fn name(&self) -> &'static str {
        match self {
            Self::TcpServer => "TCP Servidor (GNU Radio se conecta como Cliente)",
            Self::UdpSender => "UDP Emisor (Envía directamente a puerto GNU Radio)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GnuRadioFormat {
    #[default]
    Fc32, // Float32 Complex (IEEE 754 Little Endian, 8 bytes por muestra)
    Sc16, // Int16 Complex (Signed 16-bit Q15, 4 bytes por muestra)
}

impl GnuRadioFormat {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Fc32 => "Complex Float32 (fc32 - Estándar GNU Radio)",
            Self::Sc16 => "Complex Int16 (sc16 - 16-bit Signed)",
        }
    }

    pub fn bytes_per_sample(&self) -> usize {
        match self {
            Self::Fc32 => 8,
            Self::Sc16 => 4,
        }
    }
}

impl NetworkTxController {
    /// Inicia el streaming para GNU Radio (TCP Server o UDP Sender)
    #[cfg(not(target_arch = "wasm32"))]
    pub fn start_gnuradio_stream(
        &mut self,
        samples: Vec<(f32, f32)>,
        sample_rate: u32,
        protocol: GnuRadioProtocol,
        format: GnuRadioFormat,
        host: String,
        port: u16,
        continuous_loop: bool,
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
        let status = Arc::new(Mutex::new("Iniciando transmisión de red...".to_string()));

        let handle = NetworkStreamHandle {
            stop_signal: stop_signal.clone(),
            bytes_sent: bytes_sent.clone(),
            clients_connected: clients_connected.clone(),
            start_time: Instant::now(),
            status: status.clone(),
            loop_signal: Arc::new(AtomicBool::new(continuous_loop)),
            retrigger_requested: Arc::new(AtomicBool::new(false)),
            simulate_hardware: Arc::new(AtomicBool::new(false)),
            tx_attenuation_bits: Arc::new(AtomicU32::new(0.0_f32.to_bits())),
            client_gain_tenths: Arc::new(AtomicU32::new(300)),
            client_sample_rate: Arc::new(AtomicU32::new(sample_rate)),
            is_playing_signal: Arc::new(AtomicBool::new(true)),
        };

        match protocol {
            GnuRadioProtocol::TcpServer => {
                let bind_addr = format!("{}:{}", host, port);
                let listener = std::net::TcpListener::bind(&bind_addr)
                    .map_err(|e| format!("Error enlazando servidor TCP en {}: {}", bind_addr, e))?;
                listener.set_nonblocking(true)
                    .map_err(|e| format!("Error configurando nonblocking: {}", e))?;

                *status.lock().unwrap() = format!("Servidor TCP esperando conexión de GNU Radio en {}", bind_addr);

                std::thread::spawn(move || {
                    let chunk_size = 4096;
                    let bytes_per_chunk = chunk_size * format.bytes_per_sample();
                    let chunk_duration_sec = chunk_size as f64 / sample_rate as f64;
                    let chunk_duration = std::time::Duration::from_secs_f64(chunk_duration_sec);

                    let mut active_clients: Vec<std::net::TcpStream> = Vec::new();
                    let mut sample_cursor = 0;

                    while !stop_signal.load(Ordering::Relaxed) {
                        let loop_start = Instant::now();

                        // 1. Aceptar nuevos clientes sin bloquear
                        match listener.accept() {
                            Ok((stream, addr)) => {
                                let _ = stream.set_nodelay(true);
                                let _ = stream.set_nonblocking(false);
                                active_clients.push(stream);
                                if let Ok(mut c) = clients_connected.lock() {
                                    *c = active_clients.len();
                                }
                                if let Ok(mut s) = status.lock() {
                                    *s = format!("Cliente conectado desde {}. Transmitiendo...", addr);
                                }
                            }
                            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                            Err(_) => {}
                        }

                        // 2. Si hay clientes, generar y enviar bloque de muestras
                        if !active_clients.is_empty() {
                            let end_idx = (sample_cursor + chunk_size).min(samples.len());
                            let slice = &samples[sample_cursor..end_idx];
                            sample_cursor = end_idx;

                            if sample_cursor >= samples.len() {
                                if continuous_loop {
                                    sample_cursor = 0;
                                } else {
                                    if let Ok(mut s) = status.lock() {
                                        *s = "Transmisión de muestras completada.".to_string();
                                    }
                                    break;
                                }
                            }

                            // Codificar bytes según formato
                            let mut buffer = Vec::with_capacity(bytes_per_chunk);
                            match format {
                                GnuRadioFormat::Fc32 => {
                                    for &(i, q) in slice {
                                        buffer.extend_from_slice(&i.to_le_bytes());
                                        buffer.extend_from_slice(&q.to_le_bytes());
                                    }
                                }
                                GnuRadioFormat::Sc16 => {
                                    for &(i, q) in slice {
                                        let i16_i = (i.clamp(-1.0, 1.0) * 32767.0) as i16;
                                        let i16_q = (q.clamp(-1.0, 1.0) * 32767.0) as i16;
                                        buffer.extend_from_slice(&i16_i.to_le_bytes());
                                        buffer.extend_from_slice(&i16_q.to_le_bytes());
                                    }
                                }
                            }

                            // Enviar a todos los clientes activos
                            use std::io::Write;
                            active_clients.retain_mut(|client| {
                                match client.write_all(&buffer) {
                                    Ok(_) => true,
                                    Err(_) => false,
                                }
                            });

                            if let Ok(mut c) = clients_connected.lock() {
                                *c = active_clients.len();
                            }
                            bytes_sent.fetch_add(buffer.len() as u64, Ordering::Relaxed);
                        }

                        // 3. Control estricto de ritmo (Pacing) basado en la tasa de muestreo
                        let elapsed = loop_start.elapsed();
                        if elapsed < chunk_duration {
                            std::thread::sleep(chunk_duration - elapsed);
                        }
                    }

                    stop_signal.store(true, Ordering::Relaxed);
                    if let Ok(mut c) = clients_connected.lock() {
                        *c = 0;
                    }
                });
            }
            GnuRadioProtocol::UdpSender => {
                let target_addr = format!("{}:{}", host, port);
                let socket = std::net::UdpSocket::bind("0.0.0.0:0")
                    .map_err(|e| format!("Error abriendo socket UDP local: {}", e))?;

                *status.lock().unwrap() = format!("Transmitiendo UDP hacia GNU Radio en {}", target_addr);
                *clients_connected.lock().unwrap() = 1;

                std::thread::spawn(move || {
                    let chunk_size = 512; // Muestras por paquete UDP (~4KB para fc32, evita fragmentación IP)
                    let bytes_per_chunk = chunk_size * format.bytes_per_sample();
                    let chunk_duration_sec = chunk_size as f64 / sample_rate as f64;
                    let chunk_duration = std::time::Duration::from_secs_f64(chunk_duration_sec);

                    let mut sample_cursor = 0;

                    while !stop_signal.load(Ordering::Relaxed) {
                        let loop_start = Instant::now();

                        let end_idx = (sample_cursor + chunk_size).min(samples.len());
                        let slice = &samples[sample_cursor..end_idx];
                        sample_cursor = end_idx;

                        if sample_cursor >= samples.len() {
                            if continuous_loop {
                                sample_cursor = 0;
                            } else {
                                if let Ok(mut s) = status.lock() {
                                    *s = "Transmisión UDP completada.".to_string();
                                }
                                break;
                            }
                        }

                        let mut buffer = Vec::with_capacity(bytes_per_chunk);
                        match format {
                            GnuRadioFormat::Fc32 => {
                                for &(i, q) in slice {
                                    buffer.extend_from_slice(&i.to_le_bytes());
                                    buffer.extend_from_slice(&q.to_le_bytes());
                                }
                            }
                            GnuRadioFormat::Sc16 => {
                                for &(i, q) in slice {
                                    let i16_i = (i.clamp(-1.0, 1.0) * 32767.0) as i16;
                                    let i16_q = (q.clamp(-1.0, 1.0) * 32767.0) as i16;
                                    buffer.extend_from_slice(&i16_i.to_le_bytes());
                                    buffer.extend_from_slice(&i16_q.to_le_bytes());
                                }
                            }
                        }

                        if let Ok(n) = socket.send_to(&buffer, &target_addr) {
                            bytes_sent.fetch_add(n as u64, Ordering::Relaxed);
                        }

                        let elapsed = loop_start.elapsed();
                        if elapsed < chunk_duration {
                            std::thread::sleep(chunk_duration - elapsed);
                        }
                    }

                    stop_signal.store(true, Ordering::Relaxed);
                    if let Ok(mut c) = clients_connected.lock() {
                        *c = 0;
                    }
                });
            }
        }

        self.handle = Some(handle);
        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    pub fn start_gnuradio_stream(
        &mut self,
        _samples: Vec<(f32, f32)>,
        _sample_rate: u32,
        _protocol: GnuRadioProtocol,
        _format: GnuRadioFormat,
        _host: String,
        _port: u16,
        _continuous_loop: bool,
    ) -> Result<(), String> {
        Err("La transmisión de red TCP/UDP solo está disponible en la versión de escritorio.".to_string())
    }
}
