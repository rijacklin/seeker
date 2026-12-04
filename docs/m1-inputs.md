# M1 Inputs

Facts and earlier design proposals to feed into planning M1 (see [`roadmap.md`](roadmap.md)). These
are **inputs, not decisions**: confirm or revise them while planning, and record anything
significant as an ADR.

## 1. The fleet

| # | Machine | CPU | RAM | Storage | GPU | wgpu backend |
|---|---|---|---|---|---|---|
| 1 | Windows 11 desktop (development in WSL2) | Core i5 | 16 GB | 500 GB | GTX 1080 (Pascal, sm_61, 8 GB) | Vulkan / DX12 |
| 2 | Linux laptop | Core i7 | 16 GB | 500 GB | RTX 2060 Mobile (Turing, sm_75, 6 GB) | Vulkan |
| 3 | MacBook Pro (Intel) | Core i7 | 16 GB | 512 GB | AMD Radeon Pro 5300M (4 GB) | Metal |
| 4 | Linux laptop | Core i5 | 8 GB | 256 GB | none | CPU only |

- These specs are approximate. **What the worker detects at startup is the source of truth.**
- **Role suggestion (ADR-0004):** run the coordinator on the desktop, and run `seeker init --claim`
  on a different machine (e.g. laptop 2), so the root key isn't on the coordinator host.
- **Platform facts that matter for M2, not M1:**
  - PyTorch removed Pascal (GTX 1080) from its CUDA 12.8+ builds and plans 2.14 as the last
    prebuilt release for it. CUDA 13 can't compile for anything below compute capability 7.5.
  - PyTorch stopped publishing Intel-Mac builds after 2.2, so the MacBook is effectively a CPU worker
    for ML.
  - No GPU in the fleet supports bf16. Use fp16 when numeric results must agree.

## 2. Where things are developed and where they run

- **Development** happens in WSL2 on the desktop. **The binaries run natively** on each OS,
  including Windows, not inside WSL.
- WSL2's default NAT means the other machines **can't reach a coordinator running inside WSL**. For
  testing across machines during development, either run the native Windows build, or set
  `networkingMode=mirrored` in `.wslconfig`.
- A native Windows coordinator needs **one inbound firewall rule** for its gRPC port (ADR-0006).
  Workers need none, because they only connect outbound.
- **Builds:**
  - Linux: native.
  - Windows: from WSL with `cargo-xwin` (target `x86_64-pc-windows-msvc`), or build on Windows.
  - macOS Intel (`x86_64-apple-darwin`): cross-compiling from Linux is painful (SDK licensing).
    Build on the Mac, or use a CI macOS runner.

## 3. Mandelbrot job type (proposed in round 1)

- **Job parameters:** image width and height, the region of the complex plane (center and zoom, or
  bounds), and maximum iterations.
- **Splitting:** a **16×16 grid, i.e. 256 tasks** by default, configurable per job. Sizes that don't
  divide evenly are rounded up, so edge tiles are smaller. Each task carries its **exact pixel
  rectangle**.
- **Computation:** CPU in f64; GPU via `wgpu` compute shaders in f32. The two can differ, which tests
  pinning a job to one hardware class (ADR-0001, limit 5).
- **Tile output:** raw **iteration counts** (`u32`, or `f32` for smooth coloring), compressed with
  **zstd**. The client does the coloring, so the palette can change without recomputing.
- **Size check:** a 4096×4096 image is about 64 MB raw, or about 256 KB per tile, well under gRPC's
  4 MB default message limit. Tiles are stored in the `BlobStore` and referenced by digest
  (ADR-0010).
- **Getting results:** `GetJobResult` **streams** tiles one at a time, never one large message. The
  client reassembles the image and writes a PNG.
- **Demo idea:** an optional output mode that colors each tile by the worker that computed it,
  showing how the work was spread. It's also a clear way to show the disconnect test working.

## 4. Protocol operations

The original nine RPCs, plus what the ADRs have added since. Every message carries a protocol
version.

**Worker → coordinator**

| RPC | Notes |
|---|---|
| `RegisterWorker` | Includes the incarnation number and attributes (ADR-0008, ADR-0011) |
| `Heartbeat` | Every 10 s; reports offered capacity. The response carries instructions: preempt (attempt, grace), cancel (attempt), drain, newer roster available |
| `RequestTask` | Held open up to 20 s until a matching task appears (ADR-0011) |
| `ReportTaskStarted` | |
| `ReportTaskResult` | Signed over (task, attempt, fencing token, result digest) |
| `ReportTaskFailure` | |
| `ReportTaskRefused` *(new)* | Outcome `REFUSED`: failed a signature or policy check (ADR-0002, ADR-0012) |
| `Reconcile` *(new)* | On reconnect: the worker lists running attempts; the coordinator answers keep or kill |
| `Deregister` *(new)* | Graceful shutdown after draining |

**Client → coordinator**

| RPC | Notes |
|---|---|
| `SubmitJob` | The signed manifest travels as opaque bytes in an envelope (ADR-0002, ADR-0003) |
| `GetJobStatus` | |
| `GetJobResult` | Streams results from the server |
| `CancelJob` *(new)* | |

**Trust and enrollment** *(new; ADR-0004, ADR-0005)*

| RPC | Notes |
|---|---|
| `Claim` | The only request an unclaimed coordinator accepts |
| `GetRoster` | Latest signed roster plus its hash chain |
| `SubmitRosterChange` | A roster-change request |
| `ListRosterRequests` / `ApproveRosterChange` | Approval from an owner device, with matching codes |
| `Join` | A device entry signed by an invite key, or a member approval request |

**Artifacts** *(new; ADR-0010)*

| RPC | Notes |
|---|---|
| `PutBlob` | Streamed upload |
| `GetBlob` | Streamed download |
| `HasBlob` | Lets callers skip uploads the coordinator already has |
