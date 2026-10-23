# Phase 1 API Coverage — Declaration

No external API integration: phase 1 binds local TcpListener sockets, parses a host:port TargetAddr, and wires a CLI config contract in-process — sockets, not external APIs.

**Detector signal review:** `api-coverage.cjs` reported `detected: true` on a single signal — "wire" + "endpoint" from the "two-endpoint wire" phrase describing the tokio::io::duplex in-memory test pair in `examples/spike.rs`. No integration surface exists on either side; the signal is a false positive — no coverage matrix to produce.