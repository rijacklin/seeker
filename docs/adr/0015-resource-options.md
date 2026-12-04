# ADR-0015: Resource options

- **Status:** Accepted
- **Date:** 2026-12-04
- **Extends:** [ADR-0008](0008-resource-and-attribute-vocabulary.md)

## Context

Some tasks can run on different hardware: "1 GPU, or else 2 CPU cores". Blender (M3) needs this for
CPU fallback, and M1 runs one Mandelbrot job across GPU and CPU machines.

ADR-0008's constraints are joined with AND, and OR is only possible inside one attribute (`in`).
They can't say "1 GPU or 2 CPU cores", because those are different amounts of counted resources.

The core must not learn what an application means (ADR-0001). Details such as f32 vs f64, or
whether two GPU vendors give identical results, belong to the job type.

## Decision

1. **A signed job lists one or more resource options, in order of preference.** Each option has:
   - a name
   - counted resources: CPU cores, memory, GPUs (ADR-0008)
   - constraints (ADR-0008)
   - runtime settings: bytes that the job type and runtime understand and the core never reads
2. **The scheduler picks the first option the worker can satisfy** with its free capacity
   (ADR-0012). The assignment names that option, the worker checks that it's in the signed job, and
   the signed result names it ([ADR-0014](0014-task-integrity-and-identity.md)).
3. **Pinning needs nothing new.** A job that must run on one kind of hardware lists one option, or
   adds constraints to its options.
4. **Application details stay in the job type.** The job type turns things like f32 vs f64 into
   options and constraints. If finer control is needed later, it's added as a new field on the job,
   without changing options. For example, "every task in this job must use the same option", or the
   accelerator resolution rules in D11.
5. **Refuse rather than pretend.** If no worker can satisfy any option, the task fails with "no
   worker can run this". `seeker run --plan` explains why, option by option.

## Consequences

**Positive**

- One job can use GPU and CPU machines together.
- The core still reasons only about resources, constraints and trust.

**Negative / costs**

- A job with several options can mix results from different hardware, unless its job type pins
  it.
- The scheduler checks up to one match per option for each worker.

## References

- Kubernetes Dynamic Resource Allocation: prioritized list of device requests (KEP-4816).
