# Roadmap — `sdr-network` (`sdr-network-rs`)

## Visión y Alcance

`sdr-network` es un crate en Rust puro (`std::net`, **0 dependencias obligatorias** en el núcleo) diseñado con cuatro objetivos concretos:

1. **Servir cualquier fuente como cualquier SDR en red:** exponer muestras desde un SDR físico o un archivo I/Q (vía feature opcional `io` con `iq-files` o traits) mediante protocolos SDR de red.
2. **Cliente universal, relay y grabación:** conectarse como cliente a servidores SDR en red para retransmitirlos a otro protocolo (*bridge/relay*) o guardarlos como archivo I/Q.
3. **Emulación de SDRs e imperfecciones:** simular y emular dispositivos SDR reales y sus limitaciones/imperfecciones (pasos de ganancia, piso de ruido, atenuación, saturación, cuantización, etc.) para experimentar sin hardware físico.
4. **Compartición multi-cliente:** distribuir un único SDR o archivo I/Q a uno o varios clientes simultáneamente.

## Política de Versionado (`MAJOR.MINOR.PATCH`)

Este proyecto sigue [Semantic Versioning](https://semver.org/lang/es/) para proteger la compatibilidad de los proyectos consumidores:

- **`MAJOR` (`X.0.0`):** cambios incompatibles en la API pública (o estabilización en `1.0.0`).
- **`MINOR` (`0.X.0`):** nuevas capacidades compatibles hacia atrás (multi-cliente, nuevos protocolos, clientes, perfiles de emulación).
- **`PATCH` (`0.0.X`):** correcciones de bugs, mejoras internas y refactorizaciones/modularización sin romper la API pública.

---

## `v0.1.0` — Base Inicial (Actual)
- [x] Servidor/emulador **RTL-TCP** (`rtl_tcp` protocolo binario + comandos de frecuencia, sample rate y ganancia `R820T_GAINS_TENTHS_DB`).
- [x] Transmisor **GNU Radio UDP / TCP** (`fc32`, `sc16`).
- [x] Simulación básica integrada (`simulate_hardware`, atenuación y ruido mínimo).
- [x] Arquitectura sin dependencias externas obligatorias (`std::net` + `std::thread`).

---

## `v0.1.1` — Modularización Interna (`PATCH`)
- [x] Dividir `src/lib.rs` en módulos claros sin romper la API pública ni cambiar las firmas existentes:
  - `controller.rs` (`NetworkTxController`, `NetworkStreamHandle`, `NetworkStreamStats`).
  - `gnuradio.rs` (`GnuRadioProtocol`, `GnuRadioFormat`, `start_gnuradio_stream`).
  - `rtl_tcp.rs` (`R820T_GAINS_TENTHS_DB`, `ActiveRtlClient`, `FastRng`, `start_rtl_tcp_server`).
- [x] Mantener todos los re-exports en `src/lib.rs`.

---

## `v0.2.0` — Multi-cliente y Abstracción de Fuentes/I/Q (`MINOR`)
- [ ] **Soporte multi-cliente simultáneo** en `std::net` mediante canal broadcast de bloques I/Q (1 SDR / archivo I/Q → N clientes).
- [ ] **Trait `IqSource`** para desacoplar el origen de muestras de los servidores de red.
- [ ] **Integración real de `feature = "io"`** con `iq-files` para leer/servir y grabar flujos I/Q directamente.

---

## `v0.3.0` — Clientes SDR y Modo Bridge/Relay (`MINOR`)
- [ ] **Cliente `rtl_tcp`** y **receptor UDP/TCP**.
- [ ] **Modo Grabación (`feature = "io"`):** conectar cliente → archivo I/Q (`iq-files`).
- [ ] **Modo Bridge / Relay:** recibir desde un servidor SDR remoto y retransmitir hacia otro protocolo/servidor.

---

## `v0.4.0` — Emulación de Perfiles SDR e Imperfecciones (`MINOR`)
- [ ] **Perfiles de emulación** (rangos de frecuencia, pasos de ganancia discretos, ancho de banda).
- [ ] **Modelado de imperfecciones/limitaciones** (piso de ruido, saturación/clipping, cuantización, offset DC) para experimentar sin hardware físico.

---

## `v0.5.0` — Protocolos Adicionales (`MINOR`)
- [ ] **SDR++ Server:** servidor/emulador compatible con el protocolo binario ligero de SDR++.
- [ ] **SpyServer (Airspy Network):** servidor y cliente compatible con el protocolo SpyServer.
- [ ] **RFspace (NetSDR / SDR-IP):** emulador y cliente de red.
- [ ] **Spectran HTTP / Streams Web:** exposición de flujo I/Q y espectro por HTTP.

---

## `v1.0.0` — API Estable (`MAJOR`)
- [ ] Congelación y estabilización de la API pública para integración a largo plazo.
