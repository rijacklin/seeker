# M1 Plan

How M1 gets built. Goal and scope: [`roadmap.md`](roadmap.md). Facts about the fleet and
earlier proposals: [`m1-inputs.md`](m1-inputs.md).

## Decisions made for M1

| ADR | In short |
|---|---|
| [0013](adr/0013-signed-data-format-and-checking.md) | Everything signed uses one envelope. Check the signature before reading the data. |
| [0014](adr/0014-task-integrity-and-identity.md) | One hash covers all of a job's tasks. Job ID = hash of the signed job. Results name the job and task. |
| [0015](adr/0015-resource-options.md) | A job lists resource options, e.g. "1 GPU" or else "2 CPU cores". The scheduler picks the first that fits. |
| [0016](adr/0016-tls-identity-and-swappable-security.md) | Self-signed TLS certificates for now. Every security method has one place to swap it. |

## API

Four gRPC services in `seeker.v1`:

| Service | Calls |
|---|---|
| Worker | `RegisterWorker`, `Heartbeat`, `RequestTask` (waits up to 20 s), `ReportTaskStarted`, `ReportAttemptOutcome`, `Reconcile`, `Deregister` |
| Jobs | `SubmitJob`, `GetJobStatus`, `GetJobResult` (stream), `CancelJob` |
| Trust | `Claim`, `GetRoster`, `SubmitRosterChange`, `ListRosterRequests`, `ApproveRosterChange`, `Join` |
| Blobs | `PutBlob` (stream; the hash is checked on upload), `GetBlob` (stream), `HasBlob` |

Changes from [`m1-inputs.md`](m1-inputs.md):

- `ReportTaskResult`, `ReportTaskFailure` and `ReportTaskRefused` become one call:

  ```
  ReportAttemptOutcome(attempt ID, fencing token, outcome)
    outcome = succeeded (signed result) | failed (reason) | refused (reason) | preempted
  ```

  - It adds the missing way to report a preemption the worker started itself (low memory,
    `seeker worker gpu off`).
  - Stale reports and attempts that belong to another worker are rejected in one place.
  - It matches ADR-0011's outcome table. A new outcome later is a new option, not a new call.
  - `ReportTaskStarted` stays separate, because the task hasn't ended. The coordinator decides
    LOST, FENCED and CANCELLED itself, so workers never report them.
- A task assignment carries:
  - the attempt ID and fencing token
  - the lease deadline
  - the signed job
  - the task spec and its proof
  - the chosen resource option
  - which GPU to use
- `GetJobResult` streams signed results. The client downloads the outputs with `GetBlob`.
- Mandelbrot's settings get their own small `.proto` package. The core treats them as plain bytes.

## What goes in `seeker-core`

- IDs, hashes, keys and signature checks; the envelope and `Verified<T>` (ADR-0013).
- The task hash tree and its proofs (ADR-0014).
- The roster: applying changes, and checking the chain and the expiry.
- `authorize()` (ADR-0007).
- Attributes, constraints, resource options and matching (ADR-0008, ADR-0015).
- Job, task and attempt state machines, retry limits and backoff (ADR-0011).
- The worker's policy check: accept or refuse (ADR-0002, ADR-0012).
- Deciding when a task is done: "the first valid result wins" for now (ADR-0014).
- The `JobType`, `Runtime`, `Store`, `BlobStore` and `Signer` traits. They can be async without
  depending on tokio, so the core stays pure.

## Running a task

- The worker starts `seeker task-exec` as a child process for each task (ADR-0009).
- The child reads its settings and inputs, and writes its output to a file.
- The parent hashes the output and signs the result. **The worker's key never reaches the child.**
- Polite stop: the parent closes the child's stdin. After the grace period the child is killed.
  This works the same on Windows, which has no SIGTERM.
- The runtime's `wait()` says how the task ended (ADR-0009). The worker turns that into an outcome:
  completed → SUCCEEDED, failed or timed out → FAILED, stopped for preemption → PREEMPTED.
- GPU detection also runs in a child process, so a driver crash can't take the worker down.

## The roster in M1

Only what the four-machine test needs.

| In M1 | Why |
|---|---|
| Claiming the coordinator | The first setup step. It creates the first roster: your owner device and the coordinator. |
| Inviting and joining workers | The only way to add the other machines |
| Removing a device | Needed if a laptop is lost or a test goes wrong |
| 7-day expiry and renewal | Stops a hacked coordinator hiding a removal forever. Renewal keeps the fleet running past a week. |

| Later | Why it can wait |
|---|---|
| Inviting other people | M1 has one person. Still in the MVP (ADR-0007), just after M1. |
| Key rotation every 90 days | M1 won't run for 90 days |
| Recovery code | If the owner laptop is lost during M1, set the test fleet up again |
| Changing root keys with 2 approvals | M1 has one root key |
| Keys locked in a TPM or Secure Enclave | Each platform needs its own code. M1 uses the OS keychain. |

- Each later feature is a new kind of roster entry, so adding it doesn't change the format.
- A worker that sees an entry kind it doesn't know **rejects the whole roster**. Skipping the entry
  could mean missing a removal. So workers must be updated before a new entry kind is used.
- Machines without a keychain service (e.g. Linux without a desktop) fall back to a key file only
  the owner can read, with a warning.

## Build order

The riskiest parts come first. Everything after step 4 runs end to end.

| # | Step | Why here |
|---|---|---|
| 0 | Build setup: compile `.proto` files with `protox` (nothing to install), get the Windows cross-build (`cargo-xwin`) working, add CI checks that core stays pure and that `coordinator` and `worker` don't import each other | Build trouble on Windows and macOS shows up first |
| 1 | Mandelbrot on CPU and GPU, locally, on all four machines | Biggest platform risk |
| 2 | Core logic, with property tests | No I/O; everything later depends on it |
| 3 | `.proto` files and generated code | |
| 4 | Coordinator, worker and client talking over mTLS from the start, using a hand-written roster | An insecure mode never exists |
| 5 | Task lifecycle: heartbeats, leases, retries, stale reports, cancel | |
| 6 | Task child process: low priority, limits, one task per GPU, preemption | |
| 7 | Setup commands: `coordinator up`, `init --claim`, `invite`, `join` | |
| 8 | Fault tests: a test job type that can sleep, fail, crash or hang and that takes an input file; simulated network outages with the `turmoil` crate | |
| 9 | Run on all four machines, the disconnect test, the image colored by worker | Milestone done |

## Things to watch

- **Mandelbrot tiles finish too fast.** A tile can take less time than starting a process and the
  GPU, and the disconnect test needs tasks still running when a worker drops. Pick demo settings so
  each task takes 1–10 s. Zooming in deep doesn't help, because f32 runs out of precision at about
  100,000× zoom.
- **Linux cgroups need extra systemd setup for a normal user.** For M1: low priority and rlimits
  everywhere, Job Objects on Windows, cgroups only where they're available.
- **Mandelbrot has no input files**, so the test job type takes one to test the input hash check.
- **Nothing in M1 makes the coordinator preempt a task**, because there are no job priorities. Test
  preemption with `seeker worker gpu off` while a task runs.
- **The worker checks capacity itself too.** If the coordinator overcommits it, the worker refuses
  the task.
