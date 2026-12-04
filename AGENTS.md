# Seeker - A distributed computing platform that puts your idle compute to work.

## High-Level Description

Seeker is a distributed computing platform that leverages idle computing resources to complete work. Distrubted clients register their computing resources and constraints with seeker, which aggregates the available resources into a central, managed pool. The fundamental objective is to allow a user to submit a computational workload without needing to know which physical machine will execute it. Seeker assumes responsibility for discovering resources, scheduling workloads, monitoring execution and recovering from failures.

**Why this is interesting**: The fundamental problem is optimizing computation across an unreliable, heterogeneous infrastructure. It could eventually support distributed inference, rendering, scientific computing or compilation.

**Starting Technologies**: Rust, gRPC, BullMQ

## Tasks

### 0. Starting point description

This project will start as an MVP that manages physical computers on my local home network. Eligible client computers will install `seeker-worker` and `seeker-cli`, which will allow them to register with `seeker-coordinator` (hosted on this machine) and assign their compute (along with constraints so that the coordinator doesn't consume 100% of their resources).

The goal at the end of the task list will be to run a Mondelbrot simulation workload across synchronous, heterogeneous, compute. There are four available machines locally with roughly the following compute specifications (if these specs aren't accurate, use identifying information provided by `seeker-worker` as source of truth):

1. Windows 11/WSL2 desktop with core i5 CPU, 16GB ram, 500GB storage, GTX 1080 GPU
2. Linux laptop with core i7 CPU, 16GB ram, 500GB storage, RTX 2060 Mobile GPU
3. Macbook Pro (Intel) with core i7 CPU, 16GB ram, 512GB storage, AMD Radeon Pro 5300M
4. Linux laptop with core i5 GPU, 8GB ram, 256GB storage, no GPU

### 1. Build a worker daemon

The `seeker-worker` package will discover the compute available on the machine and register it with the coordinator using the following json schema:

```json
{
  "worker_id": "worker-001",
  "hostname": "desktop-01",
  "architecture": "x86_64",
  "operating_system": "linux",
  "resources": {
    "cpu_cores": 8,
    "memory_total_mb": 16384,
    "memory_available_mb": 10240
  },
  "constraints": {
    "max_concurrent_tasks": 4,
    "max_cpu_cores": 4,
    "max_memory_mb": 4096
  }
}
```
```
```

For this MVP, the constraints will be calculated such that the resources allocated from any client will not exceed 50% of their overall compute at any given time. In the future, the worker will be extended to provide an interface that allows the user of a client to manually set constraints.

### 2. Implement the coordinator

For this MVP, `seeker-coordinator` will be limited to the following four subsystems:

1. **Worker registry**: Maintains a record of connected workers, their capabilities, available resources and last heartbeat.
2. **Task queue**: Stores submitted tasks that are waiting to be executed; Leverage `bullmq-official` (a Rust cargo crate).
3. **Scheduler**: Determine which worker should execute a task. To start, this will simply identify an eligible worker with sufficient available resources.
4. **State management**: Track the lifecycle of a task (PENDING -> ASSIGNED -> RUNNING -> { COMPLETED -> success; FAILED -> retry task, set back to PENDING } )

The coordinator should be the authoritative source of task state. Workers report events, but the coordinator determines which state transitions are valid.

### 3. Design the communication protocol

The `seeker-protocol` package will leverage gRCP/protobuff and define the following communication protocol:

Operation | Sender | Receiver
-----------------------------------------
RegisterWorker    | Worker | Coordinator
Heartbeat         | Worker | Coordinator
RequestTask       | Worker | Coordinator
ReportTaskStarted | Worker | Coordinator
ReportTaskResult  | Worker | Coordinator
ReportTaskFailure | Worker | Coordinator
SubmitJob         | Client | Coordinator
GetJobStatus      | Client | Coordinator
GetJobResult      | Client | Coordinator

This architecture will be pull-based (i.e., workers need to request tasks from the coordinator).

### 4. Goal: Successfully render Mondelbrot set

Instead of calculating an entire image on one machine, divide the image into tiles and distribute the calculation of each tile across multiple workers. The goal is to have the following workflow complete successfully:

1. Client submits the image dimensions and Mandelbrot parameters.
2. Coordinator divides the image into 256 tasks.
3. Workers independently request and calculate tiles.
4. Workers return their calculated pixel data.
5. Coordinator collects the results.
6. Client retrieves and reconstructs the final image.

### 5. Testing fault-tolerance

After completing the goal, run the Mandelbrot set and purposely disconnect a client. The `seeker-coordinator` should detect this and reassign the disconnected client's unfinished task.
