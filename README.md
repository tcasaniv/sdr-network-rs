# sdr-network

[![Crates.io](https://img.shields.io/crates/v/sdr-network.svg)](https://crates.io/crates/sdr-network)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)

Crate en Rust puro (`std::net`, cero dependencias obligatorias) para emular servidores SDR por red y transmitir/recibir flujos de muestras I/Q.

## Características (v0.1.0)

- **Servidor RTL-TCP (`rtl_tcp`):** Compatible con SDR#, SDR++, GQRX, CubicSDR y clientes `rtl_tcp`, con soporte de comandos de sintonización, frecuencia de muestreo y ganancia.
- **Stream GNU Radio UDP/TCP:** Envío de muestras I/Q en formatos `ComplexFloat32` (`cf32`), `ComplexInt16` (`cs16`) y `ComplexUint8` (`cu8`).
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

## Roadmap

Consulta [ROADMAP.md](ROADMAP.md) para ver la planificación de protocolos futuros (multi-cliente, clientes SDR, **SDR++ Server**, **SpyServer**, **RFspace**, **Spectran HTTP**).

## Repositorio

- Código fuente: <https://github.com/tcasaniv/sdr-network-rs>

## Licencia

GPL-3.0-or-later
