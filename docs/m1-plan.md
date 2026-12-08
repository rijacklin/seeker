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

Only what the three-machine test needs.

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
| 1 | Mandelbrot on CPU and GPU, locally, on all three machines | Biggest platform risk |
| 2 | Core logic, with property tests | No I/O; everything later depends on it |
| 3 | `.proto` files and generated code | |
| 4 | Coordinator, worker and client talking over mTLS from the start, using a hand-written roster | An insecure mode never exists |
| 5 | Task lifecycle: heartbeats, leases, retries, stale reports, cancel | |
| 6 | Task child process: low priority, limits, one task per GPU, preemption | |
| 7 | Setup commands: `coordinator up`, `init --claim`, `invite`, `join` | |
| 8 | Fault tests: a test job type that can sleep, fail, crash or hang and that takes an input file; simulated network outages with the `turmoil` crate | |
| 9 | Run on all three machines, the disconnect test, the image colored by worker | Milestone done |

## Demo settings

Measured in step 1 on all three machines. Used for the step 9 run and the disconnect test.

### What the settings must do

- **The disconnect test needs tasks running when a worker drops.** So workers should spend most of
  their time in tasks that take 1–10 s. Longer tasks make the test slow, and shorter ones may finish
  before the disconnect.
- **Not every task can take 1–10 s.** A pixel inside the set costs `max_iterations`; a pixel
  outside costs a few hundred at most. Any view with part of the set in it has some tiles that cost
  thousands of times more than others. A view entirely outside the set has even tiles, but a GPU
  tile there would need about 500 million pixels to last 1 s. Fast tiles take milliseconds, so they
  barely count toward the time a worker spends busy.
- **Every task pays a fixed cost:** starting the task process (ADR-0009), and for GPU tasks opening
  the GPU, measured at 0.03–0.8 s. Views that are mostly fast tiles spend 30–40% of GPU time on that.
  A view that is mostly inside the set keeps it near 20%.
- **GPUs need large tiles.** A tile of a few thousand pixels can't keep a GPU busy. The GPU job uses
  tiles of 256×256 pixels.
- **One job uses one hardware class**, because f32 and f64 give slightly different images. A GPU is
  about 100–350× faster than a 2-thread CPU task, so each class gets its own settings.

### The settings

Both jobs show the same view: seahorse valley, between the main cardioid and the period-2 bulb.

| | GPU job | CPU job |
|---|---|---|
| Center, zoom | −0.75 + 0.1i, 4 | −0.75 + 0.1i, 4 |
| Image | 4096 × 4096 | 2048 × 2048 |
| Grid | 16 × 16 = 256 tasks of 256 × 256 pixels | 16 × 16 = 256 tasks of 128 × 128 pixels |
| `max_iterations` | 5,000,000 | 100,000 |
| Resources per task | 1 GPU | 2 CPU cores |
| Work, most expensive task | 328 billion iterations | 1.6 billion iterations |
| Tasks that take 1–10 s | about 180 of 256 | about 175 of 256 |
| Whole job, all three machines | about 3.5 min | about 1 min |

Measured time of the most expensive tasks (a sample of 37 tiles per machine):

| Machine | GPU job | CPU job, 2 threads |
|---|---|---|
| Windows desktop, GTX 1080 (Vulkan) | 2.1 s | 2.9 s |
| Arch laptop, RTX 2060 (Vulkan) | 1.7 s | 2.9 s |
| MacBook, Radeon 5300M (Metal) | 6.7 s | 3.3 s |

Workers spend over 90% of their time in tasks of 1–10 s, before per-task process costs (step 6)
are added.

### Measured speeds

From `seeker dev mandelbrot`, in billions of iterations per second, on large tiles:

| Machine | GPU | CPU, per thread |
|---|---|---|
| Windows desktop | GTX 1080: 140 (Vulkan), 144–161 (DX12) | 0.27 |
| Arch laptop | RTX 2060: 124–188 (Vulkan) | 0.10–0.25 |
| MacBook | Radeon 5300M: 35–48 (Metal); Intel UHD 630: 7 | 0.24 |

### Checking settings again

Run a sample of the tiles on each machine. `--every 7` renders every 7th tile, so the sample covers
every row and column. `--tile-csv` writes each tile's work and time.

```bash
seeker dev mandelbrot --device gpu --width 4096 --height 4096 --center-re=-0.75 --center-im=0.1 --zoom 4 --max-iterations 5000000 --every 7
```

```bash
seeker dev mandelbrot --device cpu --threads 2 --width 2048 --height 2048 --center-re=-0.75 --center-im=0.1 --zoom 4 --max-iterations 100000 --every 7
```

### Later

- A GPU tile whose pixels have all escaped still runs every remaining slice, so a fast tile takes
  50–150 ms instead of a few. A counter of pixels still running would let it stop early.

## Things to watch

- **Mandelbrot tiles finish too fast** at ordinary settings: a few milliseconds, less than starting
  a process and the GPU. The demo settings below fix this. Zooming in deep doesn't help, because
  f32 runs out of precision at a few thousand × zoom for a 4096-pixel image; the GPU refuses beyond
  that.
- **Linux cgroups need extra systemd setup for a normal user.** For M1: low priority and rlimits
  everywhere, Job Objects on Windows, cgroups only where they're available.
- **Mandelbrot has no input files**, so the test job type takes one to test the input hash check.
- **Nothing in M1 makes the coordinator preempt a task**, because there are no job priorities. Test
  preemption with `seeker worker gpu off` while a task runs.
- **GPU watchdogs.** Windows resets the GPU if one submission runs longer than about 2 s (TDR), and
  a 1–10 s task is longer than that. The GPU renderer runs the iteration loop in slices of about
  2²⁹ iterations per submission and keeps each pixel's state between them. Slicing by rows instead
  left the GPU mostly idle (30× slower at 1M iterations). The waits between slices are also where
  a task will notice a polite stop (step 6).
- **The worker checks capacity itself too.** If the coordinator overcommits it, the worker refuses
  the task.
