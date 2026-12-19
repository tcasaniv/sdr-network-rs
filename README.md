# sdr-network

[![Crates.io](https://img.shields.io/crates/v/sdr-network.svg)](https://crates.io/crates/sdr-network)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)

Crate en Rust puro (`std::net`, cero dependencias obligatorias) para emular servidores SDR por red, conectar clientes remotos y compartir o grabar flujos de muestras I/Q.

## Características (`v0.1.0`)

- **Servidor RTL-TCP (`rtl_tcp`):** Compatible con SDR#, SDR++, GQRX, CubicSDR y clientes `rtl_tcp`, con soporte de comandos de sintonización, frecuencia de muestreo y ganancia (`R820T_GAINS_TENTHS_DB`).
- **Stream GNU Radio UDP/TCP:** Envío de muestras I/Q en formatos `Fc32` (`cf32`) y `Sc16` (`cs16`).
- **Simulación básica integrada:** Atenuación, modo loop/retrigger y simulación de hardware mínima (`simulate_hardware`) sin dependencias externas.
- **Cero dependencias obligatorias:** Basado exclusivamente en `std::net` y `std::thread`.

## Instalación

```toml
[dependencies]
sdr-network = "0.1"
```

Opcionalmente, con soporte para archivos I/Q (`iq-files`):

```toml
[dependencies]
sdr-network = { version = "0.1", features = ["io"] }
```

## Versionado y Roadmap

`sdr-network` sigue [Semantic Versioning](https://semver.org/lang/es/) (`MAJOR.MINOR.PATCH`).  
Consulta [ROADMAP.md](ROADMAP.md) para ver la visión del proyecto y las próximas fases (`v0.1.1` modularización, `v0.2.0` multi-cliente/fuentes I/Q, `v0.3.0` clientes/relay, `v0.4.0` perfiles e imperfecciones SDR, `v0.5.0` nuevos protocolos).

## Repositorio

- Código fuente: <https://github.com/tcasaniv/sdr-network-rs>

## Licencia

GPL-3.0-or-later
