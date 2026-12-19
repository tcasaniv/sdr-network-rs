# Roadmap — `sdr-network` (`sdr-network-rs`)

Planificación de desarrollo por fases para servidores, emuladores y clientes SDR por red en Rust.

---

## v0.1.0 — Base de Red (Actual)
- [x] Servidor/emulador **RTL-TCP** (`rtl_tcp` protocolo binario + comandos de frecuencia, sample rate y ganancia).
- [x] Transmisor **GNU Radio UDP / TCP** (`cf32`, `cs16`, `cu8`).
- [x] Arquitectura sin dependencias externas (`std::net` + `std::thread`).

---

## v0.2.0 — Multi-cliente y Clientes SDR
- [ ] **Soporte multi-cliente simultáneo** en `std::net` mediante canal broadcast de bloques I/Q (varios clientes conectados al mismo servidor).
- [ ] **Clientes SDR (`rtl_tcp` / `udp`):**
  - Recibir muestras I/Q desde un servidor SDR remoto.
  - **Modo Bridge / Relay:** recibir desde un servidor SDR y retransmitir hacia otro protocolo/servidor.
  - **Modo Grabación (`feature = "io"`):** guardar el flujo I/Q recibido directamente a disco usando `iq-files`.

---

## v0.3.0 — Protocolos Binarios de Red Estándar
- [ ] **SDR++ Server:** servidor/emulador compatible con el protocolo binario ligero de SDR++.
- [ ] **SpyServer (Airspy Network):** servidor y cliente compatible con el protocolo SpyServer.

---

## v0.4.0 — Hardware Específico y Web/HTTP
- [ ] **RFspace (NetSDR / SDR-IP):** emulador y cliente de red.
- [ ] **Spectran HTTP / Streams Web:** exposición de flujo I/Q y espectro por HTTP.
