# ADR-0011: Liveness and task lifecycle

- **Status:** Accepted. The signed result in section 5 is extended by
  [ADR-0014](0014-task-integrity-and-identity.md).
- **Date:** 2026-12-04

## Context

The coordinator is the authority on task state. Workers only report events; the coordinator decides
which state changes are valid. Workers run on unreliable machines: laptops close, Wi-Fi drops,
processes crash.

In an asynchronous network, a dead machine can't be told apart from a slow one, so every failure
detector is ultimately based on timeouts (Chandra & Toueg, JACM 1996). The design also has to handle
**zombie workers**: a worker that was declared lost, but is still running and later reports a
result.

## Decision

### 1. Liveness

- **Unary gRPC calls.** Workers send a heartbeat every **10 seconds**.
  - After **15 seconds** without one, the worker is **SUSPECT** and gets no new tasks.
  - After **30 seconds**, it's **LOST**: its attempts are marked LOST and their tasks requeued.
- **Incarnation numbers.** Each worker process start gets a new incarnation. When a new incarnation
  registers, every attempt held by the old one is LOST immediately, without waiting for the timeout
  (SWIM, Das et al., DSN 2002).
- **Graceful shutdown:** the worker drains its running attempts, then sends `Deregister`. A forced
  `Deregister` marks its attempts LOST immediately.
- **Heartbeat responses carry instructions:**
  - preempt attempt X with grace period G (ADR-0009)
  - cancel attempt X
  - drain
  - a newer roster is available (ADR-0005)

  This gives server-to-worker communication without long-lived streams.

### 2. `RequestTask` waits for work

The coordinator holds a `RequestTask` call open for up to **20 seconds** until a matching task
appears, instead of the worker polling in a tight loop. Precedents: SQS long polling; the GitHub
Actions runner.

### 3. Task and job state machines

**Task states:** PENDING → ASSIGNED → RUNNING → COMPLETED, plus FAILED (terminal) and CANCELLED.

| From | Event | To |
|---|---|---|
| PENDING | Matched to a `RequestTask` | ASSIGNED: new attempt, fencing token, lease |
| ASSIGNED | `Started` (valid token) | RUNNING |
| ASSIGNED, RUNNING | Result (valid token, valid signature) | COMPLETED. Accepted from ASSIGNED too, because the `Started` message can be lost. |
| ASSIGNED, RUNNING | An attempt ends with an outcome that allows a retry (table below) | PENDING. Failures use exponential backoff with jitter. |
| ASSIGNED, RUNNING | A budget is used up, or no worker will accept the task | FAILED |
| Any non-terminal | `CancelJob` | CANCELLED |

**Job states:** PENDING → RUNNING → COMPLETED / FAILED / CANCELLED. **Fail fast** is the default:
a terminally failed task fails the job and cancels the remaining tasks.

### 4. Attempt outcomes

| Outcome | Meaning | Budget |
|---|---|---|
| SUCCEEDED | Valid result accepted | n/a |
| FAILED | The task reported a failure, or exceeded its maximum run time | **3** failures |
| LOST | Lease expired, worker LOST, or a new incarnation registered | **5** losses, counted separately, because a task that crashes its worker looks like a lost worker |
| PREEMPTED | Resources reclaimed (ADR-0009) | None |
| REFUSED | The worker rejected the task on a signature or policy check (ADR-0002) | None. The task is never offered to that worker again. If no eligible worker will accept it, the task FAILS with "no worker accepts this job". |
| FENCED | A report from an attempt that has already been replaced | Ignored |
| CANCELLED | The job was cancelled | n/a |

### 5. Zombie workers

- **Fencing tokens:** every attempt has a token, and every report carries it. A report with a stale
  token is answered with `FENCED`, and the worker abandons the work.
- **Reconcile on reconnect:** a reconnecting worker lists the attempts it's still running, and the
  coordinator answers keep or kill for each one.
- **The signed result covers (task id, attempt id, fencing token, result digest).** Otherwise a
  compromised coordinator could copy a valid result into a different task.
- **Deterministic tasks:** if the job type marks its tasks as deterministic, the first valid result
  wins, even from an attempt that has since been replaced.

## Consequences

**Positive**

- Lost work is detected within 30 seconds, and immediately when a worker restarts.
- Stale and late reports can't corrupt state.
- Refusals for policy reasons don't burn retry budgets and are reported clearly.

**Negative / costs**

- A network blip longer than 30 seconds causes work to be redone.
- Long-held `RequestTask` calls keep one connection per idle worker open.

## References

- C. Gray, D. Cheriton, "Leases: An Efficient Fault-Tolerant Mechanism for Distributed File Cache
  Consistency", SOSP 1989.
- M. Burrows, "The Chubby lock service for loosely-coupled distributed systems", OSDI 2006
  (sequencers).
- M. Kleppmann, *Designing Data-Intensive Applications*, ch. 8 (fencing tokens).
- J. Dean, S. Ghemawat, "MapReduce: Simplified Data Processing on Large Clusters", OSDI 2004.
- A. Das, I. Gupta, A. Motivala, "SWIM", DSN 2002 (incarnation numbers).
- T. Chandra, S. Toueg, "Unreliable Failure Detectors for Reliable Distributed Systems", JACM 1996.
- Nomad: handling disconnected clients. Amazon SQS: long polling.
