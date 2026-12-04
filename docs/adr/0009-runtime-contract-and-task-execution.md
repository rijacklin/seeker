# ADR-0009: Runtime contract and task execution

- **Status:** Accepted. Amended on 2026-12-04: section 1 adds `wait()`.
- **Date:** 2026-12-04

## Context

Under ADR-0001, runtimes are the plugins that run tasks on real hardware. Isolation tiers (D8) and
resolving the accelerator stack on each machine (D11) are details of individual runtimes, not of the
core. The core only needs to define the contract every runtime implements, plus the execution rules
that apply to all of them.

## Decision

### 1. The `Runtime` trait (in `seeker-core`)

```
detect()                        -> attributes   // what this machine can do for this runtime (ADR-0008)
prepare(task)                   -> Env          // resolve, fetch, cache: accelerator resolution lives here
run(env, limits, permissions)   -> Handle       // isolation lives here
wait(handle)                    -> ExitReport   // how the task ended (amendment, see below)
preempt(handle, grace) / cancel(handle)
isolation_tier()                -> Tier
```

**Amendment: `wait()`.** The original trait could start and stop a task but had no way to learn
that it had finished, or how. `wait()` returns an `ExitReport`:

- how the task ended: completed, failed, stopped for preemption, stopped for cancellation, or timed
  out
- the exit code and the last lines of error output
- where the output file is

The runtime reports how the task ended because only the code that stopped a process knows why. A
killed process looks the same whatever the reason, and guessing from the exit code could charge a
preemption to the retry budget (ADR-0011).

### 2. Every task runs in its own process, from day one

The worker starts the `seeker` binary again as a child process (`seeker task-exec`), including for
built-in task types. This gives:

- **Crash isolation:** a GPU driver fault kills the task, not the worker.
- **Limits enforced by the OS:** cgroups v2 on Linux and Job Objects on Windows. macOS has no
  equivalent, so it relies on resource limits (rlimits) and process priority, which is weaker.
- **One execution path** that every later runtime reuses.

Precedent: Chrome's multi-process architecture (Reis & Gribble, "Isolating Web Programs in Modern
Browser Architectures", EuroSys 2009).

### 3. MVP: built-in runtime only

The MVP ships only the built-in runtime, which runs Mandelbrot on CPU (f64) and on GPU via `wgpu`
(f32). See [`roadmap.md`](../roadmap.md).

### 4. Preemption is a normal outcome

- The v1 protocol includes a **`PREEMPTED`** attempt outcome. It does **not** count against the
  failure or lost budgets.
- The coordinator sends a heartbeat directive: "preempt attempt X, grace period G". The default G is
  30 seconds: a polite stop signal, then a forced kill.
- **Checkpoints:** a later attempt will be able to resume from a content-addressed checkpoint
  artifact. The protobuf fields are **reserved now but not implemented**.

### 5. Deferred to the runtime that needs them

- **Isolation tiers (D8):** the T1 process sandbox, T2 gVisor, T3 VM, T4 confidential computing.
  Designed with the M2 Python runtime.
- **Accelerator resolution (D11):** per-worker environments, a union of GPU architectures,
  `compatible`/`strict` version consistency. Designed with the M2 Python runtime.

## Consequences

**Positive**

- The MVP needs no sandbox and no environment resolution, yet the execution path is already the
  final one.
- New runtimes plug in without touching the core.

**Negative / costs**

- Starting a process for each task costs time. That's negligible for coarse-grained tasks (seconds
  to minutes), but it rules out very fine-grained work. That's consistent with the vision.
- OS limits are uneven across platforms; macOS is the weakest.
