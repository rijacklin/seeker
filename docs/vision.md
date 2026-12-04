# Seeker: Vision and Principles

> Status: agreed working vision (2026-12-04). This supersedes the original task list in `AGENTS.md`,
> which is kept for history and is being revised. Architecture decisions live in [`adr/`](adr/).

## Vision

Seeker aims to be the **most secure and most user-friendly** way to run work across heterogeneous
compute: physical machines, VMs and containers. Think "Laravel for distributed computing":
conventions over configuration, batteries included, excellent developer experience.

A user describes a job at the level of their domain ("render frames 1–1000 of `scene.blend`",
"embed this dataset"). Seeker splits it into independent units of work, delegates them to whatever
capable hardware is available and idle, and collects the results. The user never manages tasks,
machines or GPU toolchains by hand.

- **Start:** the author's own machines on a home LAN.
- **End state:** one product that serves everyone from homelab users to data-center operators who
  want to harvest idle capacity.
- **Lineage:** Condor ("A Hunter of Idle Workstations", ICDCS 1988), BOINC and Ray (OSDI 2018).
  Seeker is positioned on security, ease of use, and harvesting idle and heterogeneous capacity, for
  **coarse-grained** work (seconds to minutes per task), not fine-grained millisecond tasks.
- **First target user:** someone with GPUs in two or more (possibly heterogeneous) machines who wants
  to run ML or rendering work across them.

## Principles

1. **Secure by default and invisible.** This is the Tailscale/Caddy/Deno model. Any security control
   that needs user configuration will be misconfigured, so every control has a zero-config default.
2. **The golden path is the product.**
   `install → seeker init → seeker invite → seeker join <token> → seeker run → seeker ui`.
   Target: under 5 minutes from install to a job running on 3 machines.
3. **One binary, one protocol, at every scale.** Enterprise features (SSO, role-based access control,
   audit, high availability, multi-tenancy) are layers on top, never a separate product.
4. **Swappable drivers with embedded defaults.** The store, queue and blob storage are drivers. The
   default is embedded (SQLite); Redis/BullMQ and Postgres are optional scale-out drivers.
5. **The core never learns about the application.** Domain knowledge lives in job types and
   runtimes; see [ADR-0001](adr/0001-layered-architecture-and-plugin-tiers.md).
6. **A compromised coordinator cannot run anything a worker's owner didn't authorize.** See
   [ADR-0002](adr/0002-workers-do-not-trust-the-coordinator.md).
7. **"Most secure" must be measurable.** No plaintext ever, no long-lived *bearer* credentials
   (ADR-0005), deny by default, signed reproducible releases, an audit log, a published threat model, and an external
   audit before 1.0.
8. **Refuse rather than pretend.** Work that can't be split, fits on no machine, or needs guarantees
   Seeker can't give is rejected with a clear reason.
