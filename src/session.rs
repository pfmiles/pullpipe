//! Durable yamux session layer (MUX-01..04, D-01..D-09): one physical
//! connection between local and remote carries a remote-opened control stream
//! (yamux id 1) with the strict bidirectional `[version][role]` hello (D-09)
//! plus one local-opened data stream per accept whose first frame is the
//! validated data hello (D-08). ONE drive task per session owns the
//! `yamux::Connection` (RESEARCH Pattern 1): a 15 s heartbeat tick wakes the
//! parked poll so the internal RTT sampler emits a genuine yamux PING (D-04 —
//! no application heartbeat), and inbound-freshness misses (3 full silent
//! windows ≈ 45 s) declare the session dead (D-03/D-05). Session death poisons
//! every `SessionStream` triage adapter so the pump's unchanged error path
//! surfaces `ConnectionReset`, never a graceful EOF (D-01). Backpressure is
//! pure TCP: yamux's always-on credit windows, zero explicit queues, zero
//! stall timers (D-06/D-07).

use std::future::poll_fn;
use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll};
use std::time::Duration;

use futures::FutureExt;
use futures::io::{AsyncRead as FAsyncRead, AsyncWrite as FAsyncWrite};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::{mpsc, oneshot, watch};
use tokio_util::compat::{Compat, FuturesAsyncReadCompatExt, TokioAsyncReadCompatExt};
use yamux::{Connection, Mode, Stream};

use crate::hello::{HelloRole, read_control_hello, write_control_hello};
use crate::pump::Resettable;

/// D-03's locked ping cadence (injectable via `SessionConfig::hb_interval`).
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(15);
/// D-03's locked miss threshold: 3 consecutive silent windows ≈ 45 s.
pub const HEARTBEAT_MISSES: u32 = 3;
/// D-03/D-05's locked death window — the accept-time freshness threshold.
pub const SESSION_DEAD_AFTER: Duration = Duration::from_secs(45);
/// OQ2 stream cap (spike value; the 8 MiB window satisfies the
/// ≥ 256 KiB × 16 invariant — see `yamux_config`).
pub const MAX_NUM_STREAMS: usize = 16;

/// Injectables (RESEARCH Pattern 4): every clock AND the MUX-03 stream cap the
/// session layer consults is a `SessionConfig` field so the WR-06 stale-gate
/// and silent-death / cap-overflow fixtures run in milliseconds or at a small
/// cap, never 45 s of real sleeping or 15 open streams.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionConfig {
    /// The ping-tick cadence (production: `HEARTBEAT_INTERVAL`, 15 s).
    pub hb_interval: Duration,
    /// The accept-gate / death window (production: `SESSION_DEAD_AFTER`, 45 s).
    pub dead_after: Duration,
    /// The bound on the control-hello exchange awaits — the ready-leg family
    /// (production: `local::READY_WAIT`, 1 s).
    pub ready_wait: Duration,
    /// The fixed redial rhythm (production: `remote::REDIAL_INTERVAL`, 2 s) —
    /// carried so the whole timing membrane is injectable in one struct.
    pub redial_interval: Duration,
    /// The opener-side data-stream ceiling (MUX-03): the production
    /// `yamux_config()` reserves `MAX_NUM_STREAMS` (16) slots and the control
    /// stream takes exactly one, so production cedes 15 concurrent data
    /// streams. Callers with a custom yamux Config MUST keep its
    /// `max_num_streams` strictly above this value (one slot for the control
    /// stream) — the gate below keeps `poll_new_outbound` from ever seeing
    /// `TooManyStreams`, which yamux converts into a connection cleanup.
    pub max_data_streams: usize,
}

impl SessionConfig {
    /// The production membrane: 15 s / 45 s / 1 s / 2 s (D-02/D-03/D-05) and
    /// 15 data streams on the 16-slot yamux config (MUX-03, D-06/D-08).
    pub fn production() -> Self {
        Self {
            hb_interval: HEARTBEAT_INTERVAL,
            dead_after: SESSION_DEAD_AFTER,
            ready_wait: crate::local::READY_WAIT,
            redial_interval: crate::remote::REDIAL_INTERVAL,
            max_data_streams: MAX_NUM_STREAMS - 1,
        }
    }
}

/// The recorded explicit Configuration (D-06/D-08 — never bare defaults,
/// RESEARCH Pitfall 5): 16 streams, an 8 MiB connection receive-window cap (the
/// hard per-session memory bound behind yamux's always-on credit windows),
/// read-after-close on (explicit default parity — the D-01 triage adapter
/// preempts the drained-EOF path), and a 16 KiB split-send size (explicit
/// default parity).
pub fn yamux_config() -> yamux::Config {
    let mut cfg = yamux::Config::default();
    cfg.set_max_num_streams(16);
    cfg.set_max_connection_receive_window(Some(8 * 1024 * 1024));
    cfg.set_read_after_close(true);
    cfg.set_split_send_size(16 * 1024);
    cfg
}

/// Process-wide monotonic epoch: last-activity stamps are milliseconds since
/// this instant, so they fit an `AtomicU64` and the accept gate stays a single
/// atomic read (the WR-06 race window is that one read).
static EPOCH: OnceLock<tokio::time::Instant> = OnceLock::new();

fn epoch() -> tokio::time::Instant {
    *EPOCH.get_or_init(tokio::time::Instant::now)
}

fn stamp_now() -> u64 {
    epoch().elapsed().as_millis() as u64
}

fn stamp_instant(stamp: u64) -> tokio::time::Instant {
    *EPOCH.get_or_init(tokio::time::Instant::now) + Duration::from_millis(stamp)
}

/// A session-lost error in the D-01 surface shape: the pump's unchanged error
/// branch classifies it as a reset, never a graceful close.
fn session_lost(what: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::ConnectionReset,
        format!("{what}: session lost (D-01)"),
    )
}

/// D-05 liveness-counting wrapper installed BEFORE `Connection::new` so every
/// byte the connection actually moves — inbound reads, and outbound writes
/// whose flush real egress latched — data, window updates, PING/PONG frames
/// included — refreshes the shared stamp (RESEARCH Pattern 4: any direction
/// counts, because pongs are not otherwise observable). An idle poll that
/// flushes nothing must NOT refresh the stamp: yamux's `Active::poll` flushes
/// the socket on every poll, so stamping in `poll_flush` alone would make the
/// freshness stamp self-refresh on the drive tick instead of tracking
/// wire-borne traffic (D-05's literal any-direction-traffic reading) and
/// would keep a dead parked handle reading fresh for
/// ~`dead_after − hb_interval` after its last real byte.
struct CountingIo<S> {
    inner: S,
    last_activity: Arc<AtomicU64>,
    /// Latched by `poll_write` on `Ok(n > 0)`; consumed by `poll_flush` — the
    /// outbound stamp lands only when real egress reached the socket.
    wrote_bytes: bool,
}

impl<S: FAsyncRead + Unpin> FAsyncRead for CountingIo<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut [u8],
    ) -> Poll<io::Result<usize>> {
        match Pin::new(&mut self.inner).poll_read(cx, buf) {
            Poll::Ready(Ok(n)) => {
                if n > 0 {
                    self.last_activity.store(stamp_now(), Ordering::Relaxed);
                }
                Poll::Ready(Ok(n))
            }
            other => other,
        }
    }
}

impl<S: FAsyncWrite + Unpin> FAsyncWrite for CountingIo<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        // Latch real egress: the stamp itself is written at flush time (the
        // byte counts are not visible there; the latch carries the evidence).
        let poll = Pin::new(&mut self.inner).poll_write(cx, buf);
        if let Poll::Ready(Ok(n)) = &poll {
            if *n > 0 {
                self.wrote_bytes = true;
            }
        }
        poll
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match Pin::new(&mut self.inner).poll_flush(cx) {
            Poll::Ready(Ok(())) => {
                // Only egress actually written this poll cycle refreshes
                // liveness (D-05's "any direction") — an empty flush (yamux
                // polls its socket every drive wake) must never self-refresh.
                if self.wrote_bytes {
                    self.last_activity.store(stamp_now(), Ordering::Relaxed);
                    self.wrote_bytes = false;
                }
                Poll::Ready(Ok(()))
            }
            other => other,
        }
    }

    fn poll_close(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_close(cx)
    }
}

/// The command channel contract between the rest of the program and the one
/// drive task (RESEARCH Pattern 1: `Connection` is never shared across tasks).
enum DriveCmd {
    /// Open a new outbound stream; the drive task replies the stream or the
    /// reason on the oneshot. The bool asks for opener-side cap accounting
    /// (true = data stream, counted; false = control stream, uncounted).
    Open(oneshot::Sender<io::Result<Stream>>, bool),
    /// Take session-long custody of the control stream: owned by the drive
    /// task so it lives exactly as long as the session (D-09 keeps the
    /// control channel open; dropping it at teardown emits RST, moot once the
    /// socket dies).
    KeepControl(Stream),
}

/// The shareable half of a durable session — the atomic liveness state plus
/// the command channel into the drive task. The local role's serve loop
/// consults `is_fresh` and calls `open_stream` per accept; the remote role
/// consumes inbound data streams via `next_inbound_stream`. Dropping the LAST
/// handle aborts the drive task, which closes the physical connection
/// (deterministic teardown for evicted/abandoned sessions).
pub struct SessionHandle {
    alive: Arc<AtomicBool>,
    alive_rx: watch::Receiver<bool>,
    last_activity: Arc<AtomicU64>,
    live_streams: Arc<AtomicUsize>,
    dead_after: Duration,
    data_cap: usize,
    open_cmd_tx: mpsc::UnboundedSender<DriveCmd>,
    streams_rx: tokio::sync::Mutex<mpsc::Receiver<Stream>>,
    drive: Option<tokio::task::JoinHandle<()>>,
}

impl Drop for SessionHandle {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::SeqCst);
        if let Some(drive) = self.drive.take() {
            // Kills only a session nobody references anymore — an evicted
            // pooled session or a shutdown straggler; a normally dead drive
            // is already finished and aborts as a no-op.
            drive.abort();
        }
    }
}

impl SessionHandle {
    /// D-05 accept gate, one atomic read of the shared stamp: the session may
    /// serve an accept only when its last observed traffic sits inside the
    /// heartbeat-death window. Zero accept-time probing (WR-06).
    pub fn is_fresh(&self, now: tokio::time::Instant) -> bool {
        now.saturating_duration_since(stamp_instant(self.last_activity.load(Ordering::Relaxed)))
            <= self.dead_after
    }

    /// Whether the drive task still considers the session alive.
    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Relaxed)
    }

    /// The live outbound-stream count — the opener-side cap accounting the
    /// 03-02 overflow fixture consumes against the session's data cap.
    pub fn live_streams(&self) -> usize {
        self.live_streams.load(Ordering::Relaxed)
    }

    /// The opener-side data-stream ceiling this session enforces (the
    /// configured `SessionConfig::max_data_streams` — production: 15, one
    /// stream short of the 16-slot yamux config so the control stream
    /// keeps its slot).
    pub fn max_data_streams(&self) -> usize {
        self.data_cap
    }

    /// Open a data stream on the session (D-08, local side), bounded by the
    /// serialized drive-task cap check: overflow fails fast here and resets
    /// only this accept — the session survives (RESEARCH Pitfall 3). The gate
    /// refuses BEFORE `poll_new_outbound` because yamux converts an outbound
    /// `TooManyStreams` into a full connection cleanup (session death), which
    /// is precisely the self-DoS this cap exists to prevent.
    pub async fn open_stream(&self) -> io::Result<SessionStream> {
        if !self.is_alive() {
            return Err(session_lost("open_stream"));
        }
        if self.live_streams() >= self.data_cap {
            return Err(io::Error::new(
                io::ErrorKind::ConnectionReset,
                format!(
                    "stream cap reached ({}) — resetting this accept (MUX-03 fail-fast)",
                    self.data_cap
                ),
            ));
        }
        let (reply_tx, reply_rx) = oneshot::channel();
        self.open_cmd_tx
            .send(DriveCmd::Open(reply_tx, true))
            .map_err(|_| session_lost("open_stream"))?;
        let stream = reply_rx.await.map_err(|_| session_lost("open_stream"))??;
        Ok(SessionStream::new(
            stream.compat(),
            self.alive.clone(),
            Some(self.live_streams.clone()),
        ))
    }

    /// The next inbound data stream the local side opened (remote role);
    /// `None` once the session is dead and the registry channel closed — the
    /// redial loop's session-death signal.
    pub async fn next_inbound_stream(&self) -> Option<Stream> {
        self.streams_rx.lock().await.recv().await
    }

    /// Wrap a registry stream as the D-01 triage adapter (remote role);
    /// inbound streams are never counted against the opener-side cap.
    pub fn wrap_inbound_stream(&self, stream: Stream) -> SessionStream {
        SessionStream::new(stream.compat(), self.alive.clone(), None)
    }

    /// Resolve as soon as the drive task declares the session dead — the
    /// event-driven teardown wakeup for the acceptor (never a busy poll).
    pub async fn wait_death(&self) {
        let mut rx = self.alive_rx.clone();
        if !*rx.borrow() {
            return;
        }
        // Err = sender dropped = the drive is gone = death.
        let _ = rx.changed().await;
    }
}

/// D-01 triage adapter (RESEARCH Pattern 2): tokio AsyncRead/AsyncWrite over a
/// compat-wrapped yamux stream. Every poll consults the session poison flag
/// FIRST and surfaces `Err(ConnectionReset)` — a dead session can never look
/// like a graceful EOF to the pump. A peer RST (`is_closed()` reached before
/// this half ever FIN'd) is triaged the same way — but once OUR `poll_shutdown`
/// sent the FIN, `Closed` is the graceful double-FIN completion, so reads
/// delegate to yamux's drain-then-EOF and finish as `Ok(0)` (T1). A peer FIN
/// still reads `Ok(0)` so T1 half-close survives; dropping the adapter without
/// `poll_close` makes yamux emit a real RST frame.
pub struct SessionStream {
    inner: Compat<Stream>,
    alive: Arc<AtomicBool>,
    /// `Some` = opened locally through `SessionHandle::open_stream`; the drop
    /// guard releases the opener-side cap slot. `None` = inbound registry
    /// stream (uncounted).
    open_count: Option<Arc<AtomicUsize>>,
    /// Set the moment our poll_shutdown ran (orderly FIN ahead): from then on
    /// `is_closed()` cannot prove a peer RST — the graceful double-FIN also
    /// ends in `Closed` — so the read triage must let yamux drain to EOF.
    /// This is RESEARCH A1's "adjust adapter logic only" correction, pinned
    /// here by the mux_m1 swap-under fidelity fixtures.
    fin_sent: bool,
}

impl SessionStream {
    fn new(
        inner: Compat<Stream>,
        alive: Arc<AtomicBool>,
        open_count: Option<Arc<AtomicUsize>>,
    ) -> Self {
        Self {
            inner,
            alive,
            open_count,
            fin_sent: false,
        }
    }
}

impl Drop for SessionStream {
    fn drop(&mut self) {
        // Opener-side cap accounting (Pitfall 3): the drive task incremented
        // on the successful open; the stream's end releases the slot.
        if let Some(counter) = &self.open_count {
            counter.fetch_sub(1, Ordering::Relaxed);
        }
        // Dropping the wrapped yamux stream without `poll_close` sends the
        // ResetStream command — a real RST frame — via yamux's
        // `on_drop_stream`; a properly closed stream emits nothing (P3).
    }
}

impl Resettable for SessionStream {
    /// No-op on purpose: the yamux RST is emitted by the drop-without-close
    /// path above (RESEARCH Pattern 3) — there is no socket linger to arm.
    fn reset_half(&self) {}
}

impl AsyncRead for SessionStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if !self.alive.load(Ordering::Relaxed) {
            return Poll::Ready(Err(session_lost("read")));
        }
        // T2 triage: a stream that reached Closed before THIS half ever sent
        // its FIN can only be a peer RST — yamux's drain-then-EOF must never
        // mask it. After our own FIN, Closed is the graceful double-FIN
        // completion and reads delegate to yamux's drain to Ok(0) (T1).
        if self.inner.get_ref().is_closed() && !self.fin_sent {
            return Poll::Ready(Err(session_lost("read")));
        }
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl AsyncWrite for SessionStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        if !self.alive.load(Ordering::Relaxed) || self.inner.get_ref().is_closed() {
            return Poll::Ready(Err(session_lost("write")));
        }
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        if !self.alive.load(Ordering::Relaxed) {
            return Poll::Ready(Err(session_lost("flush")));
        }
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        // The orderly teardown direction: tokio shutdown → compat → yamux
        // poll_close → FIN (the T1 chain). No triage here — an error already
        // surfaced on read/write and the pump's error branch owns the reset.
        // Record that OUR FIN went out: from here on a Closed stream is the
        // graceful completion, not a provable peer RST (see poll_read).
        self.fin_sent = true;
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// The bootstrap of a session's shared state: liveness flag + death watch,
/// the shared activity stamp, the opener-side stream counter, and the
/// MUX-03 data-stream ceiling both the handle and the drive task gate on.
struct SessionShared {
    alive: Arc<AtomicBool>,
    alive_tx: watch::Sender<bool>,
    alive_rx: watch::Receiver<bool>,
    last_activity: Arc<AtomicU64>,
    live_streams: Arc<AtomicUsize>,
    data_cap: usize,
}

/// Build the session liveness state shared by the drive task, the handle, and
/// every stream adapter.
fn shared_state(data_cap: usize) -> SessionShared {
    let alive = Arc::new(AtomicBool::new(true));
    let (alive_tx, alive_rx) = watch::channel(true);
    let last_activity = Arc::new(AtomicU64::new(stamp_now()));
    let live_streams = Arc::new(AtomicUsize::new(0));
    SessionShared {
        alive,
        alive_tx,
        alive_rx,
        last_activity,
        live_streams,
        data_cap,
    }
}

/// Flip the D-01 poison flag and fire the death watch — every adapter starts
/// erroring with `ConnectionReset` on its next poll.
fn poison(alive: &Arc<AtomicBool>, alive_tx: &watch::Sender<bool>) {
    alive.store(false, Ordering::SeqCst);
    let _ = alive_tx.send(false);
}

/// Abort the drive task: dropping the `Connection` closes the physical socket
/// — the D-09 teardown for a session rejected during the control handshake.
fn teardown_session(drive: &tokio::task::JoinHandle<()>) {
    drive.abort();
}

/// Shared inbound handling for the drive loop's two poll sites (the select
/// arm and the tick's drain-first poll): register a new stream with the
/// bounded registry, or treat a yamux error/EOF as session death (D-01).
/// Returns `Break(())` when the drive task must exit (the poison flag has
/// already been flipped); `Continue(())` otherwise.
fn on_inbound(
    stream: Option<Result<Stream, yamux::ConnectionError>>,
    streams_tx: &mut mpsc::Sender<Stream>,
    alive: &Arc<AtomicBool>,
    alive_tx: &watch::Sender<bool>,
) -> std::ops::ControlFlow<()> {
    match stream {
        Some(Ok(stream)) => match streams_tx.try_reserve() {
            Ok(permit) => {
                permit.send(stream);
                std::ops::ControlFlow::Continue(())
            }
            Err(_) => {
                // Bounded registry (Shared Pattern 7): no consumer capacity →
                // the newcomer is dropped without poll_close → RST (fail-fast).
                tracing::info!("stream registry full/closed; reset inbound stream");
                std::ops::ControlFlow::Continue(())
            }
        },
        Some(Err(e)) => {
            tracing::info!("yamux connection error — session dead: {e} (D-01)");
            poison(alive, alive_tx);
            std::ops::ControlFlow::Break(())
        }
        None => {
            tracing::info!("yamux connection closed — session dead (D-01)");
            poison(alive, alive_tx);
            std::ops::ControlFlow::Break(())
        }
    }
}

/// The ONE drive task per session (RESEARCH Pattern 1): a biased select of the
/// heartbeat tick, the inbound-stream poll, and the open-command channel.
/// `poll_next_inbound` returning `Ok(None)` or `Err` is the session-death
/// signal — the poison flag flips, the watch fires, every adapter starts
/// erroring (D-01). The tick's re-poll lets the internal RTT sampler emit a
/// genuine yamux PING at the locked cadence (D-04).
#[allow(clippy::too_many_arguments)] // the pieces are the fixed session topology
async fn drive_task<S>(
    plain: S,
    cfg: yamux::Config,
    mode: Mode,
    mut streams_tx: mpsc::Sender<Stream>,
    mut cmd_rx: mpsc::UnboundedReceiver<DriveCmd>,
    alive: Arc<AtomicBool>,
    alive_tx: watch::Sender<bool>,
    last_activity: Arc<AtomicU64>,
    live_streams: Arc<AtomicUsize>,
    data_cap: usize,
    timings: SessionConfig,
) where
    S: FAsyncRead + FAsyncWrite + Unpin,
{
    let counting = CountingIo {
        inner: plain,
        last_activity: last_activity.clone(),
        wrote_bytes: false,
    };
    let mut conn = Connection::new(counting, cfg, mode);
    // Session-long custody of the control stream (KeepControl): held open for
    // the session, dropped exactly at teardown.
    let mut _control: Option<Stream> = None;
    let mut hb = tokio::time::interval(timings.hb_interval);
    // One evaluation per real silence, not one per scheduled tick: the default
    // `Burst` re-fires every deadline a runtime stall skipped, and three
    // back-to-back catch-up ticks are exactly how one ~45 s stall fabricated
    // three "silent windows" on a healthy session (ubuntu CI false-death).
    hb.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut first_tick = true;
    let mut misses: u32 = 0;
    loop {
        tokio::select! {
            biased;
            _ = hb.tick() => {
                if first_tick {
                    // tokio's interval fires its first tick immediately — skip
                    // it so a fresh session is never judged stale on its first
                    // instant (its stamp was just written anyway).
                    first_tick = false;
                } else {
                    // Drain already-buffered wire bytes BEFORE judging the
                    // window: the peer's pings queued in the kernel during a
                    // runtime stall refresh the stamp, so a healthy session
                    // congested for one stall must never read as three silent
                    // windows (D-03/D-04 idle survival). The poll alone reads
                    // whatever the socket buffer holds, even when it returns
                    // Pending for want of a full stream.
                    if let Some(inbound) = poll_fn(|cx| conn.poll_next_inbound(cx)).now_or_never() {
                        if on_inbound(inbound, &mut streams_tx, &alive, &alive_tx).is_break() {
                            return;
                        }
                    }
                    // A miss = one FULL silent window with zero inbound or
                    // outbound traffic (OQ1/A6 — pongs are not observable, so
                    // byte freshness is the honest signal). Count the MEASURED
                    // elapsed windows, not evaluations: with Skip one stall
                    // yields one tick, and a long silence is its own width in
                    // windows — burst counting fabricated a death from a
                    // single stall (D-03/D-04 semantics unchanged: 3 full
                    // silent windows of wire truth still poison).
                    let age = tokio::time::Instant::now().saturating_duration_since(
                        stamp_instant(last_activity.load(Ordering::Relaxed)),
                    );
                    if age >= timings.hb_interval {
                        let windows = age.as_millis() / timings.hb_interval.as_millis();
                        misses = misses.saturating_add(windows.min(u32::MAX as u128) as u32);
                        if misses >= HEARTBEAT_MISSES {
                            tracing::info!(
                                "session heartbeat dead after {misses} consecutive silent windows — tearing down (D-03/D-04)"
                            );
                            poison(&alive, &alive_tx);
                            return;
                        }
                    } else {
                        misses = 0;
                    }
                }
                // The next loop iteration re-polls the connection and the
                // woken poll lets rtt::next_ping emit a real yamux PING
                // (D-04 — drive-tick heartbeat, no application ping).
                tokio::task::yield_now().await;
            }
            inbound = poll_fn(|cx| conn.poll_next_inbound(cx)) => {
                if on_inbound(inbound, &mut streams_tx, &alive, &alive_tx).is_break() {
                    return;
                }
            }
            Some(cmd) = cmd_rx.recv() => {
                match cmd {
                    DriveCmd::Open(reply, counted) => {
                        if counted && live_streams.load(Ordering::Relaxed) >= data_cap {
                            // The serialized opener-side cap (Pitfall 3): the
                            // refusal happens HERE, before poll_new_outbound —
                            // yamux answers an outbound overshoot with
                            // TooManyStreams and converts that into a full
                            // connection cleanup, so the inbound side must
                            // never see the overflow and poll_new_outbound
                            // must never see the cap (session kill stays
                            // unreachable, T-3-05).
                            let _ = reply.send(Err(io::Error::new(
                                io::ErrorKind::ConnectionReset,
                                format!(
                                    "stream cap reached ({data_cap}) — resetting this accept (MUX-03 fail-fast)"
                                ),
                            )));
                        } else {
                            match poll_fn(|cx| conn.poll_new_outbound(cx)).await {
                                Ok(stream) => {
                                    if counted {
                                        live_streams.fetch_add(1, Ordering::Relaxed);
                                    }
                                    let _ = reply.send(Ok(stream));
                                }
                                Err(e) => {
                                    // A genuine yamux-side open failure (a
                                    // dying connection, not the cap): reply
                                    // with the cause — the drive's next
                                    // inbound poll declares the death.
                                    let _ = reply.send(Err(io::Error::new(
                                        io::ErrorKind::ConnectionReset,
                                        format!("outbound stream open failed: {e}"),
                                    )));
                                }
                            }
                        }
                    }
                    DriveCmd::KeepControl(stream) => {
                        _control = Some(stream);
                    }
                }
            }
        }
    }
}

/// Local-side session entry (Mode::Server, D-09): configures the accepted
/// physical socket (TRSP-04), spawns the drive task, takes the remote's FIRST
/// stream (the control, yamux id 1), validates its `[1][ROLE_REMOTE]` hello
/// and replies `[1][ROLE_LOCAL]` — strict: any version/role mismatch tears the
/// session down with ONE diagnostic line before any data stream is served.
pub async fn accept_ready<S>(
    conn: S,
    peer: Option<std::net::SocketAddr>,
    cfg: yamux::Config,
    timings: SessionConfig,
) -> io::Result<SessionHandle>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    // D-04-04 seam ownership: the CALLER owns the raw byte stream — it
    // configures the underlying socket (the single nodelay home) and captures
    // the peer address BEFORE the Noise wrap; this module only consumes a
    // generic async byte stream (tokio traits, compat-shimmed into the drive).
    let SessionShared {
        alive,
        alive_tx,
        alive_rx,
        last_activity,
        live_streams,
        data_cap,
    } = shared_state(timings.max_data_streams);
    let (streams_tx, mut streams_rx) = mpsc::channel::<Stream>(MAX_NUM_STREAMS);
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<DriveCmd>();
    let drive = tokio::spawn(drive_task(
        conn.compat(),
        cfg,
        Mode::Server,
        streams_tx,
        cmd_rx,
        alive.clone(),
        alive_tx,
        last_activity.clone(),
        live_streams.clone(),
        data_cap,
        timings,
    ));
    // D-09: the remote opens stream id 1 before anything else — the first
    // inbound stream IS the control stream.
    let control = match tokio::time::timeout(timings.ready_wait, streams_rx.recv()).await {
        Ok(Some(stream)) => stream,
        Ok(None) => {
            teardown_session(&drive);
            return Err(session_lost("control stream delivery"));
        }
        Err(_) => {
            teardown_session(&drive);
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!(
                    "control hello did not arrive within {:?}",
                    timings.ready_wait
                ),
            ));
        }
    };
    let mut control = control.compat();
    let role = tokio::time::timeout(timings.ready_wait, read_control_hello(&mut control)).await;
    if !matches!(role, Ok(Ok(Some(HelloRole::Remote)))) {
        // ONE precise diagnostic line (logged by the caller) before any data
        // stream is served — teardown rides the returned error.
        teardown_session(&drive);
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "control hello rejected (version/role mismatch)",
        ));
    }
    let reply = tokio::time::timeout(
        timings.ready_wait,
        write_control_hello(&mut control, HelloRole::Local),
    )
    .await;
    if !matches!(reply, Ok(Ok(()))) {
        teardown_session(&drive);
        return Err(io::Error::new(
            io::ErrorKind::BrokenPipe,
            "control hello reply failed",
        ));
    }
    cmd_tx
        .send(DriveCmd::KeepControl(control.into_inner()))
        .map_err(|_| {
            teardown_session(&drive);
            session_lost("control custody handoff")
        })?;
    tracing::info!(
        "session with {} established (control hello verified)",
        peer_label(peer)
    );
    Ok(SessionHandle {
        alive,
        alive_rx,
        last_activity,
        live_streams,
        dead_after: timings.dead_after,
        data_cap,
        open_cmd_tx: cmd_tx,
        streams_rx: tokio::sync::Mutex::new(streams_rx),
        drive: Some(drive),
    })
}

/// Remote-side session entry (Mode::Client, D-09): the caller owns the bounded
/// physical dial and its TCP configuration; this opens the control stream
/// (yamux id 1) FIRST, writes `[1][ROLE_REMOTE]`, and validates the local
/// reply `[1][ROLE_LOCAL]` — strict and bounded, teardown on any mismatch.
pub async fn establish<S>(
    conn: S,
    peer: Option<std::net::SocketAddr>,
    cfg: yamux::Config,
    timings: SessionConfig,
) -> io::Result<SessionHandle>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    // D-04-04 seam ownership — the same caller-owns-the-raw-stream contract as
    // `accept_ready`: configuration and the peer label are the caller's, the
    // byte-stream seam below is fully generic.
    let SessionShared {
        alive,
        alive_tx,
        alive_rx,
        last_activity,
        live_streams,
        data_cap,
    } = shared_state(timings.max_data_streams);
    let (streams_tx, streams_rx) = mpsc::channel::<Stream>(MAX_NUM_STREAMS);
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<DriveCmd>();
    let drive = tokio::spawn(drive_task(
        conn.compat(),
        cfg,
        Mode::Client,
        streams_tx,
        cmd_rx,
        alive.clone(),
        alive_tx,
        last_activity.clone(),
        live_streams.clone(),
        data_cap,
        timings,
    ));
    let (reply_tx, reply_rx) = oneshot::channel();
    cmd_tx
        .send(DriveCmd::Open(reply_tx, false))
        .map_err(|_| session_lost("control open dispatch"))?;
    let control = match tokio::time::timeout(timings.ready_wait, reply_rx).await {
        Ok(Ok(Ok(stream))) => stream,
        Ok(Ok(Err(e))) => {
            teardown_session(&drive);
            return Err(e);
        }
        Ok(Err(_)) => {
            teardown_session(&drive);
            return Err(session_lost("control open"));
        }
        Err(_) => {
            teardown_session(&drive);
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!(
                    "control stream open did not complete within {:?}",
                    timings.ready_wait
                ),
            ));
        }
    };
    let mut control = control.compat();
    if let Err(e) = write_control_hello(&mut control, HelloRole::Remote).await {
        // ONE precise diagnostic line (logged by the caller's redial line).
        teardown_session(&drive);
        return Err(e);
    }
    let role = tokio::time::timeout(timings.ready_wait, read_control_hello(&mut control)).await;
    match role {
        Ok(Ok(Some(HelloRole::Local))) => {}
        Ok(Ok(other)) => {
            teardown_session(&drive);
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("control hello rejected (role mismatch: {other:?})"),
            ));
        }
        Ok(Err(e)) => {
            teardown_session(&drive);
            return Err(e);
        }
        Err(_) => {
            teardown_session(&drive);
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "control hello read timed out",
            ));
        }
    }
    cmd_tx
        .send(DriveCmd::KeepControl(control.into_inner()))
        .map_err(|_| {
            teardown_session(&drive);
            session_lost("control custody handoff")
        })?;
    tracing::info!(
        "session with {} established (control hello verified)",
        peer_label(peer)
    );
    Ok(SessionHandle {
        alive,
        alive_rx,
        last_activity,
        live_streams,
        dead_after: timings.dead_after,
        data_cap,
        open_cmd_tx: cmd_tx,
        streams_rx: tokio::sync::Mutex::new(streams_rx),
        drive: Some(drive),
    })
}

/// One log-friendly peer label; sessions are established peer-driven, so an
/// address that vanished between accept and handshake is "unknown peer",
/// never anything flow-content-like (MUX-01 two-INFO discipline).
fn peer_label(peer: Option<std::net::SocketAddr>) -> String {
    peer.map(|p| p.to_string())
        .unwrap_or_else(|| "unknown peer".into())
}
