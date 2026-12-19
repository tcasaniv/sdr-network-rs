//! Controlador unificado y estadísticas de streaming en red.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Estadísticas en vivo de la transmisión de red
#[derive(Debug, Clone, Default)]
pub struct NetworkStreamStats {
    pub is_running: bool,
    pub bytes_sent: u64,
    pub clients_connected: usize,
    pub elapsed_secs: f32,
    pub throughput_kbps: f32,
    pub status_message: String,
    pub is_playing_signal: bool,
    pub client_gain_db: f32,
    pub client_sample_rate: u32,
}

#[derive(Debug, Clone)]
pub struct NetworkStreamHandle {
    pub stop_signal: Arc<AtomicBool>,
    pub bytes_sent: Arc<AtomicU64>,
    pub clients_connected: Arc<Mutex<usize>>,
    pub start_time: Instant,
    pub status: Arc<Mutex<String>>,
    pub loop_signal: Arc<AtomicBool>,
    pub retrigger_requested: Arc<AtomicBool>,
    pub simulate_hardware: Arc<AtomicBool>,
    pub tx_attenuation_bits: Arc<AtomicU32>,
    pub client_gain_tenths: Arc<AtomicU32>,
    pub client_sample_rate: Arc<AtomicU32>,
    pub is_playing_signal: Arc<AtomicBool>,
}

/// Controlador unificado de streaming en red
#[derive(Debug, Clone, Default)]
pub struct NetworkTxController {
    pub(crate) handle: Option<NetworkStreamHandle>,
}

impl NetworkTxController {
    pub fn new() -> Self {
        Self { handle: None }
    }

    pub fn is_running(&self) -> bool {
        if let Some(ref h) = self.handle {
            !h.stop_signal.load(Ordering::Relaxed)
        } else {
            false
        }
    }

    pub fn stop(&mut self) {
        if let Some(ref h) = self.handle {
            h.stop_signal.store(true, Ordering::Relaxed);
        }
        self.handle = None;
    }

    pub fn retrigger(&self) {
        if let Some(ref h) = self.handle {
            h.retrigger_requested.store(true, Ordering::Relaxed);
        }
    }

    pub fn set_loop(&self, enabled: bool) {
        if let Some(ref h) = self.handle {
            h.loop_signal.store(enabled, Ordering::Relaxed);
        }
    }

    pub fn set_simulate_hardware(&self, sim: bool) {
        if let Some(ref h) = self.handle {
            h.simulate_hardware.store(sim, Ordering::Relaxed);
        }
    }

    pub fn set_tx_attenuation(&self, att_db: f32) {
        if let Some(ref h) = self.handle {
            h.tx_attenuation_bits.store(att_db.to_bits(), Ordering::Relaxed);
        }
    }

    pub fn get_stats(&self) -> NetworkStreamStats {
        if let Some(ref h) = self.handle {
            let is_running = !h.stop_signal.load(Ordering::Relaxed);
            let bytes = h.bytes_sent.load(Ordering::Relaxed);
            let elapsed = h.start_time.elapsed().as_secs_f32().max(0.001);
            let kbps = (bytes as f32 / 1024.0) / elapsed;
            let clients = *h.clients_connected.lock().unwrap_or_else(|e| e.into_inner());
            let status = h.status.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let is_playing_signal = h.is_playing_signal.load(Ordering::Relaxed);
            let client_gain_db = (h.client_gain_tenths.load(Ordering::Relaxed) as f32) / 10.0;

            let client_sample_rate = h.client_sample_rate.load(Ordering::Relaxed);

            NetworkStreamStats {
                is_running,
                bytes_sent: bytes,
                clients_connected: clients,
                elapsed_secs: elapsed,
                throughput_kbps: kbps,
                status_message: status,
                is_playing_signal,
                client_gain_db,
                client_sample_rate,
            }
        } else {
            NetworkStreamStats::default()
        }
    }
}
