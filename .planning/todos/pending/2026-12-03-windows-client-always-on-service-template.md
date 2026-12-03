---
created: 2026-12-03T06:05:00.000Z
title: Windows client always-on service template
area: general
severity: minor
files:
  - deploy/ (future v1.x service template home)
audit_acknowledged:
  milestone: v0.1.0
  at: 2026-12-04
---

## Problem

The Phase 5 discuss (D-05-05, 2026-12-03) decided the home Windows 11 client
always-on story is OUT OF SCOPE for v0.1.0: OPS-02's letter covers systemd
(relay/Linux) + launchd (daemon/macOS); the Windows client is an interactive
home tool, and adding a service surface would expand attack surface and
maintenance for no tested use case. v1.x should revisit an always-on story —
a Windows Task Scheduler template or a Win32 service wrapper — once there is
real operator demand (e.g. a household that wants the tunnel up before login).

## Solution

v1.x: evaluate a Task Scheduler task template (logon-triggered, unprivileged,
restart-on-failure via task settings) against a Win32 service; prefer the
lowest-surface option; mirror the v0.1.0 systemd hardening set where the
platform allows (least privilege, per-user service, no SYSTEM account).
Seed candidates: deploy/pullpipe-remote-task.xml or a service wrapper doc.
Also revisit authN for an unattended client (pair-code entry needs a store).
