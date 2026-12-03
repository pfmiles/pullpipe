# Requirements: pullpipe

**Defined:** 2026-10-20
**Core Value:** T1–T6 透明性清单——TCP 语义完整保真(half-close 逐向传播、FIN/RST 区分、TCP_NODELAY、流级流控、远端解析、断线重连)

## v1 Requirements

Requirements for initial release. Each maps to roadmap phases.

### TRSP — 传输语义

- [x] **TRSP-01**: 本地进程绑定 `127.0.0.1:PORT`,对每个入站连接执行远端 dial 并建立双向字节转发泵(本地 accept → 远端 dial → 并发双向 copy)
- [x] **TRSP-02** *(T1)*: half-close 逐向传播——客户端 shutdown(WR) 后,仍能继续读到对端传输的字节;一侧 EOF 不杀死反向流
- [x] **TRSP-03** *(T2)*: FIN 与 RST 语义区分——远端目标立刻复位(RST)与优雅关闭(FIN)在本地表现为不同错误行为,不混为一谈
- [x] **TRSP-04** *(T3)*: 每个 hop 的两端 socket 一律设置 TCP_NODELAY(监听产生的 per-accept socket 与 dial 产生的 socket 都要显式设置,不继承)
- [x] **TRSP-05** *(T5)*: 目标地址与 DNS 在远端解析——本地只传目标字符串,远端 agent 每流执行一次 dial;远端 hosts/内网域名可作为目标

### MUX — 复用与流控

- [x] **MUX-01**: 单物理连接多流复用——1 条控制流(会话元数据、心跳、映射表)+ 每条本地 accept 一条数据流;帧具备 `stream_id | data | FIN | RST | window` 最小字段
- [x] **MUX-02** *(T4)*: 流级窗口流控+有界缓冲——慢消费者(对端停读)不会导致任何一侧内存无界膨胀
- [x] **MUX-03**: 并发 accept 能力——多个客户端同时连接本地监听端口,每流独立转发且彼此隔离
- [x] **MUX-04**: 心跳/保活——空闲隧道保持存活并检测对端静默死亡(NAT 静默回收场景)

### CRYP — 加密与配对

- [x] **CRYP-01**: 端到端加密——两端持有静态密钥,每隧道协商独立会话密钥;relay 在密码学上不可见内容(只搬运密文)
- [x] **CRYP-02**: 一次性码配对——通过一次性码/QR 完成公钥交换并建立隧道;配对过程防 MITM(码与交换密钥密码学绑定,低熵码永不直接喂给加密原语作 PSK)
- [x] **CRYP-03**: 密钥卫生——本地静态密钥存储为 0600 权限;relay 进程不持有、不存储任何密钥材料
- [x] **CRYP-04**: 直连模式亦复用统一加密传输层——M2 之后直连与中继共用同一 encrypted transport envelope,直连模式默认加密

### RELY — 中继

- [x] **RELY-01**: 哑中继数据面——按路由元数据把两段加密隧道拼接;编译期结构保证 relay 模块不依赖 crypto/dial 代码(零解密由构造强制)
- [x] **RELY-02**: 配对码防滥用——一次性码单次有效、带 TTL、按 NIST 风格节流;relay 侧只存码的哈希
- [x] **RELY-03** *(T6)*: 断线重连——本地监听器在隧道断线期间保持;恢复后自动重建隧道并续流;断线期间的新连接快速失败且错误清晰;重建无需重新配对

### SEC — 安全基线

- [x] **SEC-01**: 本地绑定硬默认 `127.0.0.1`;任何非 loopback 绑定需要显式选项并打印警告
- [x] **SEC-02**: 特权端口(<1024)在启动时明确报错,给出清晰提示(提权 UX 在启动时处理)
- [x] **SEC-03**: remote-side 审计日志——远端 agent 以 JSONL 记录每条入站流:来源、目标、字节数(家庭机器安心来源)

### OPS — 运维

- [x] **OPS-01**: 单二进制三角色 CLI(local / remote / relay 由参数切换),提供 --help 与参数校验
- [x] **OPS-02**: systemd/launchd 服务单元模板,支持非特权运行
- [x] **OPS-03**: 静态 musl 单二进制构建(约 500 KiB 目标):panic=abort、lto、strip 的 release profile

## v2 Requirements

Deferred to future release. Tracked but not in current roadmap.

### OPS

- **OPS-11**: 配对码的 QR 终端展示——触发条件:手工抄码变得烦人(v1.x)
- **OPS-12**: 单次调用多端口映射——触发条件:经常需要同时多个服务(v1.x;Phase 1 起设计为 N-capable,单映射发布)

## Out of Scope

Explicitly excluded. Documented to prevent scope creep.

| Feature | Reason |
|---------|--------|
| UDP / QUIC / HTTP3 转发 | 蓝图 D3 扩展位;UDP 有真实需求但非本期 |
| 远端 unix domain socket endpoint | 蓝图 §0.1 扩展位:隧道搬运纯字节,协议不动,只加 dial 类型 |
| 多用户、GUI、agent/终端会话 | 目标形态:先自用,无多用户/无 GUI |
| 与《architecture-overview.md》大系统的协议同源合并 | D1 独立极简实现;合并时靠帧适配层 |
| HTTP vhost / L7 路由 / header 改写 | L7 检查破坏字节透明性;用 nginx/caddy 立在隧道旁(反特性) |
| Dashboard / Prometheus / 插件系统 / 负载均衡 | 反特性;结构化日志 + status 子命令替代 |
| 活动连接的跨断线迁移 | 无同类产品实现;快速失败设计(T6)替代 |

## Traceability

Which phases cover which requirements. Updated during roadmap creation.

| Requirement | Phase | Status |
|-------------|-------|--------|
| TRSP-01 | Phase 2 | Complete |
| TRSP-02 | Phase 2 | Complete |
| TRSP-03 | Phase 2 | Complete |
| TRSP-04 | Phase 2 | Complete |
| TRSP-05 | Phase 2 | Complete |
| MUX-01 | Phase 3 | Complete |
| MUX-02 | Phase 3 | Complete |
| MUX-03 | Phase 3 | Complete |
| MUX-04 | Phase 3 | Complete |
| CRYP-01 | Phase 4 | Complete |
| CRYP-02 | Phase 4 | Complete |
| CRYP-03 | Phase 4 | Complete |
| CRYP-04 | Phase 4 | Complete |
| RELY-01 | Phase 4 | Complete |
| RELY-02 | Phase 4 | Complete |
| RELY-03 | Phase 4 | Complete |
| SEC-01 | Phase 1 | Complete |
| SEC-02 | Phase 1 | Complete |
| SEC-03 | Phase 5 | Complete |
| OPS-01 | Phase 1 | Complete |
| OPS-02 | Phase 5 | Complete |
| OPS-03 | Phase 1 | Complete |

**Coverage:**
- v1 requirements: 22 total
- Mapped to phases: 22
- Unmapped: 0 ✓ (one phase per requirement)

---
*Requirements defined: 2026-10-20*
*Last updated: 2026-10-20 after roadmap creation (22/22 mapped)*
