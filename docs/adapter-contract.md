# Prancer Core–Adapter Contract

**Protocol version:** 1

## 1. Scope

This contract defines the interface between the Prancer core and registered language adapters. Only `run` is mandatory. Optional operations, when implemented, must conform to their respective contracts.

The terms MUST, SHOULD and MAY denote requirements, recommendations and permissions, respectively.

## 2. Registration and responsibilities

The core MUST explicitly associate each registered language with one executable. Executable names, implementation languages and standalone interfaces are unrestricted. The adapter MUST handle requests for any year, but is not required to provide solutions for every year.

| Core | Adapter |
| --- | --- |
| Registration and language selection | Year and solution resolution |
| Authentication, sessions and input management | Solution and variant discovery |
| Execution orchestration and fallback operations | Scaffolding and preparation |
| Answer verification and submission | Solution execution and native measurements |
| Result storage | Project structure and build artifacts |

## 3. Transport

The core invokes the registered executable with `--prancer`. In this mode, the adapter MUST read one JSON object from stdin until EOF, write one JSON object to stdout, and exit. Stdout MUST contain only the response; diagnostics and logs belong on stderr. Outside protocol mode, executable behavior is unrestricted.

The adapter is responsible for resolving its workspace, project and solution paths. The adapter MUST NOT depend on the working directory from which the core invokes it.

## 4. Message contract

Every request and response MUST contain a `version` integer identifying the protocol version. This specification defines protocol version 1.

An adapter MUST NOT execute a request using an unsupported protocol version. The core MUST reject responses whose protocol version does not match the requested version.

Every request MUST contain an `operation` string identifying the requested operation. Operation-specific parameters MUST be contained within a `params` object.

Every response MUST contain a `status` string identifying the outcome of the requested operation. Operation-specific results MUST be contained within a `result` object.

The `params` and `result` objects MAY be omitted when no operation-specific data is required. Unsuccessful responses MAY contain a diagnostic `message` string.

Operation-specific parameters and results are defined in Section 5.

### 4.1 Common parameters

| Field | Type | Description |
| --- | --- | --- |
| `year` | Integer | Event year (`yyyy`) |
| `day` | Integer | Puzzle day (`dd`) |
| `part` | Integer | Puzzle part (`p`) |
| `variant` | String | Solution variant; defaults to `default` |
| `input` | String | Absolute path to a readable input file |

A target comprises `year`, `day`, `part` and `variant`. The adapter MUST NOT modify the input file.

Examples below use symbolic placeholders such as `yyyy`, `dd`, `p` and `answer`. These are JSON templates, not literal wire messages; numeric placeholders MUST be replaced with JSON numbers. The notation `dd` does not require zero-padding on the wire.

### 4.2 Response statuses

Every response MUST contain exactly one of the following `status` values:

| Status | Meaning |
| --- | --- |
| `success` | Operation completed successfully. Required result fields depend on the operation. |
| `unsolved` | Requested year, day, part or variant is unavailable. |
| `unsupported` | Requested operation is not implemented. |
| `failure` | Internal adapter or execution failure. |

Responses MAY include a diagnostic `message` string. An adapter MUST return `unsupported` for unimplemented operations.

A valid response SHOULD be followed by exit code zero, regardless of its status. Nonzero exits, crashes, timeouts and malformed responses are process or protocol failures handled by the core, not indications of an unsupported operation.

## 5. Operations

| Operation | Requirement | Purpose |
| --- | --- | --- |
| `run` | Mandatory | Execute a solution and return its answer. |
| `capabilities` | Optional | Report supported operations. |
| `prepare` | Optional | Prepare the execution environment. |
| `time` | Optional | Measure solution execution. |
| `bench` | Optional | Benchmark a solution. |
| `discover` | Optional | Enumerate available solutions. |
| `new` | Optional | Scaffold a solution. |
| `locate` | Optional | Locate a solution or resource. |

### 5.1 `run`

Execute one target against one input and return its numeric answer. The adapter does not determine answer correctness.

Request:

```json
{
  "version": 1,
  "operation": "run",
  "params": {
    "year": yyyy,
    "day": dd,
    "part": p,
    "variant": "default",
    "input": "/path/to/input"
  }
}
```

Successful response:

```json
{
  "version": 1,
  "status": "success",
  "result": {
    "answer": answer
  }
}
```

### 5.2 `capabilities`

Requires no target or input. Return an array of supported operation names, including `run`.

```json
{
  "version": 1,
  "status": "success",
  "result": {
    "capabilities": ["run", "prepare", "time", "bench", "discover", "new", "locate"]
  }
}
```

If unsupported, only `run` is assumed to be available. Capability information need not persist between core invocations.

### 5.3 `prepare`

Accept a target and a `mode` of `run`, `time` or `bench`. Prepare the required executable or environment. Preparation SHOULD be idempotent. Build artifacts and caching remain adapter-owned.

```json
{
  "version": 1,
  "status": "success"
}
```

If unsupported, the core proceeds without explicit preparation. Successful preparation SHOULD avoid redundant compilation during measured execution.

### 5.4 `time`

Accept the same parameters as `run`. Return the numeric answer and integer elapsed time in nanoseconds. Native timing excludes compilation, input loading and adapter communication, but includes solution parsing.

```json
{
  "version": 1,
  "status": "success",
  "result": {
    "answer": answer,
    "elapsed_ns": elapsed
  }
}
```

If unsupported, the core measures the wall-clock duration of `run`, including process and communication overhead.

### 5.5 `bench`

Accept a target, input and optional `options` object containing adapter-specific benchmark parameters. Benchmark one target/input combination and return its numeric answer and measurement summary. Native benchmark measurements MUST follow the measurement boundaries defined in Section 5.4. All reported durations represent time per solution execution.

The common summary MUST contain `samples`, `mean_ns`, `median_ns`, `min_ns` and `max_ns`.

```json
{
  "version": 1,
  "status": "success",
  "result": {
    "answer": answer,
    "samples": n,
    "mean_ns": mean,
    "median_ns": median,
    "min_ns": min,
    "max_ns": max
  }
}
```

If unsupported, the core repeatedly invokes `time` when available. Otherwise, the core externally measures repeated `run` operations.

### 5.6 `discover`

Accept optional `year`, `day` and `part` filters. Return an array of available targets. An empty array is a successful result.

```json
{
  "version": 1,
  "status": "success",
  "result": {
    "solutions": [
      {
        "year": yyyy,
        "day": dd,
        "part": p,
        "variant": "default"
      }
    ]
  }
}
```

If unsupported, explicitly requested targets remain executable, but reliable enumeration is unavailable.

### 5.7 `new`

Accept a target and scaffold a solution according to adapter conventions. Existing solutions MUST NOT be silently overwritten.

```json
{
  "version": 1,
  "status": "success"
}
```

If unsupported, scaffolding is unavailable.

### 5.8 `locate`

Accept optional `year`, `day`, `part` and `variant` parameters. Return an absolute path to the corresponding directory or source file according to adapter conventions.

If no target parameters are provided, return the language workspace directory. Multiple targets MAY resolve to the same path.

The returned path MUST exist. The operation MUST NOT create or modify files or directories.

```json
{
  "version": 1,
  "status": "success",
  "result": {
    "path": "/path/to/location"
  }
}
```

If the requested location is unavailable, return `unsolved`.

If unsupported, location resolution is unavailable.

## 6. Core orchestration and fallbacks

The core resolves the adapter by language, selects the effective operation, performs preparation where supported, and executes the request. The core owns iteration across targets, variants and inputs, including fallback benchmark repetitions.

An `unsupported` response permits fallback. Neither `failure` nor `unsolved` indicates an unsupported operation. The core MUST distinguish native measurements from external process measurements and MUST NOT silently compare incompatible measurement scopes. Preparation MUST correspond to the effective adapter operation rather than the originally requested core operation.