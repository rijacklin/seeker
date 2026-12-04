# Seeker - A distributed computing platform that puts your idle compute to work.

Seeker is a distributed computing platform that aggregates unused computational resources from independent machines into a single, dynamically managed compute pool. The fundamental objective is to allow a user to submit a computational workload without needing to know which physical machine will execute it. Seeker assumes responsibility for discovering resources, scheduling workloads, monitoring execution and recovering from failures.

**Why this is interesting**: The fundamental problem is optimizing computation across an unreliable, heterogeneous infrastructure. It could eventually support distributed inference, rendering, scientific computing or compilation.

**Example Technologies**: Rust, gRPC, WebAssembly, Docker, Linux cgroups, Python.
