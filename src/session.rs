//! Durable yamux session layer (MUX-01..04, D-01..D-09): one physical
//! connection carries a bidirectional version+role control hello on stream id 1
//! plus one local-opened data stream per accept. The session bodies — the
//! explicit `yamux_config()`, the single drive task with the 15 s ping tick and
//! the 3-miss inbound-freshness gate, the `SessionStream` triage adapter, and
//! the `accept_ready`/`establish` entries — are built in the next task; this
//! module is registered here so the crate stays green from the seam commit on.
