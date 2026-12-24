---
name: restazy
description: Use restazy CLI to inspect, edit, validate, and execute OpenCollection API collections. Prefer restazy commands over manually editing OpenCollection YAML when restazy supports the operation.
---

# restazy

Use restazy as the primary interface for working with OpenCollection API collections.

restazy is designed to be scriptable and agent-friendly. Prefer structured CLI commands and `--json` output over parsing human-readable output.

## Core workflow

When modifying an existing request:

1. Discover the request with `restazy-cli request list <path> --json`.
2. Inspect it with `restazy-cli request get <path> <selector> --json`.
3. Modify it using `restazy-cli request set`, `unset`, `rename`, `move`, or `reorder`.
4. Run `restazy-cli collection validate <path> --json`.
5. When runtime resolution matters, run the request with `--dry-run --json`.
6. Execute the request only when execution is appropriate.
7. Consult the [CLI reference](references/cli.md) for response assertions and bounded WebSocket execution.

Do not manually edit OpenCollection YAML unless restazy cannot perform the required operation.

## CLI reference

Before inventing a command, flag, or behavior, consult the full restazy CLI documentation.

- In the restazy repository: [docs/CLI.md](../../../docs/CLI.md)
- When installed as an agent skill: `references/cli.md`

Treat that documentation as the source of truth for CLI syntax and edge cases.

## Workspace paths

`<path>` may point to:

- a bundled OpenCollection YAML file; or
- an unbundled OpenCollection directory containing `opencollection.yml` or `opencollection.yaml`.

Use the existing workspace format. Do not convert between bundled and unbundled formats unless explicitly requested.

## Discover before changing

Do not guess request or folder selectors.

Use:

```bash
restazy-cli request list <path> --json
restazy-cli folder list <path> --json
restazy-cli environment list <path> --json
```

Inspect existing state before modifying it:

```bash
restazy-cli request get <path> <selector> --json
restazy-cli folder get <path> <selector> --json
restazy-cli collection get <path> --json
```

## Requests

Create requests with:

```bash
restazy-cli request create <path> --name <name> ...
```

To import a pasted cURL command into an existing workspace, use
`restazy-cli request import curl <path> --name <name>` with stdin, or `--file <path>`.
Choose an exact folder selector with `--parent` and a zero-based insertion position
with `--index` when needed. Import does not execute the request. Literal authorization
headers, cookies, credentials, and bodies may be saved in plaintext OpenCollection
YAML; review secrets before saving or sharing. Consult the CLI reference for the
supported cURL subset and error/output contracts.

Modify requests with:

```bash
restazy-cli request set <path> <selector> ...
```

Remove optional fields with:

```bash
restazy-cli request unset <path> <selector> ...
```

Do not assume `set` and `unset` are interchangeable. Use `unset` when a field should be removed from the OpenCollection document rather than assigned a null-like value.

Structural operations are available through:

```bash
restazy-cli request rename
restazy-cli request move
restazy-cli request reorder
restazy-cli request delete
```

Prefer these commands over direct YAML restructuring.

## Variables and environments

Before diagnosing variable-resolution problems, inspect variable usage:

```bash
restazy-cli request variables <path> <selector> --json
```

When an environment matters:

```bash
restazy-cli request get <path> <selector> \
  --environment <environment> \
  --json
```

Use runtime variables for invocation-specific values:

```bash
restazy-cli request run <path> <selector> \
  --var name=value
```

Runtime `--var` values must not be persisted unless the user explicitly asks to update an environment.

Use environment commands to persist environment state:

```bash
restazy-cli environment list
restazy-cli environment create
restazy-cli environment set
restazy-cli environment unset
restazy-cli environment rename
restazy-cli environment delete
```

## Validation

After modifying collection structure or persisted request data, run:

```bash
restazy-cli collection validate <path> --json
```

Treat validation failures as errors that should be resolved before finishing the task.

Validation checks the OpenCollection workspace itself. It is not a substitute for request runtime resolution.

## Dry runs

Use a dry run when you need to verify how a request resolves without making a network request:

```bash
restazy-cli request run <path> <selector> \
  --environment <environment> \
  --dry-run \
  --json
```

Add `--strict-variables` when unresolved variables should cause failure:

```bash
restazy-cli request run <path> <selector> \
  --environment <environment> \
  --strict-variables \
  --dry-run \
  --json
```

Dry runs use restazy's normal request preparation path but do not open a network connection.

Prefer dry runs before live execution when:

- variables or environments were changed;
- the URL or method was changed;
- GraphQL configuration was changed;
- authentication configuration was changed;
- the target environment may be sensitive.

## Executing requests

Execute with:

```bash
restazy-cli request run <path> <selector> --json
```

For response assertions, protocol restrictions, output contracts, exit codes, and
migration guidance, consult the [CLI reference](references/cli.md). `docs/CLI.md`
is its canonical source.

Do not execute requests unnecessarily when inspection, validation, or a dry run is sufficient.

Be especially cautious with requests that may mutate or delete data.

## Secrets

Never print, expose, persist, or reconstruct secret values unless explicitly required for the task.

Secret variables declared by OpenCollection do not store their secret value in the collection file.

Do not replace a secret reference such as:

```text
{{apiToken}}
```

with a literal credential.

When CLI secret resolution is required and the process environment is the intended provider, restazy supports:

```bash
--secret-provider env
```

Do not assume values stored by the desktop application's operating-system credential store are available to the CLI.

Prefer environment-based secret injection over passing secret values directly on the command line.

## JSON output

For agent workflows, prefer `--json` whenever the command supports it.

Use structured fields and stable error categories from restazy output. Do not scrape human-readable output when equivalent JSON is available.

## GraphQL

restazy stores GraphQL requests natively in OpenCollection.

Use the GraphQL-specific request fields rather than manually converting GraphQL requests into generic HTTP bodies.

Available request fields include:

```text
--graphql-query
--graphql-variables
--graphql-operation-name
--graphql-extensions
```

Do not convert an existing HTTP request into GraphQL, or GraphQL into HTTP, using `request set` if restazy does not support that conversion. Recreate the request when protocol conversion is required.

## Collection and folder metadata

Use restazy commands to modify collection and folder metadata rather than editing YAML directly:

```bash
restazy-cli collection get
restazy-cli collection set
restazy-cli collection unset

restazy-cli folder get
restazy-cli folder set
restazy-cli folder unset
```

Respect the distinction between setting a value, setting JSON null where supported, and removing a field with `unset`.

## Imports

restazy can import supported external API-client formats.

Use the dedicated import commands instead of manually converting files:

```bash
restazy-cli collection import postman <source> <destination>
restazy-cli collection import yaak <source> <destination>
```

Imports are strict by default. Only use partial import when data loss or unsupported fields are explicitly acceptable.

Export a collection as a Postman Collection v2.1 JSON file that Postman can import:

```bash
restazy-cli collection export postman <path> <destination.json>
```

Existing destination files are never overwritten.

## Safety rules

Before executing a request:

- identify the selected environment;
- inspect the effective request when necessary;
- prefer `--dry-run` if execution is not required;
- avoid destructive requests unless the user's task requires them;
- never expose secrets in output;
- do not silently change environments, credentials, or runtime variables.

When uncertain whether the user wants a persisted change or a one-time runtime override, prefer the least destructive operation.

## Preferred agent pattern

For a typical request-editing task:

```text
request list
→ request get
→ request set / unset
→ collection validate
→ request run --dry-run
→ request run --assert
```

Skip unnecessary steps when the task does not require them.

The goal is to use restazy as the authoritative interface for OpenCollection operations, while keeping changes deterministic, inspectable, and safe.
## WebSocket execution

Consult the [CLI reference](references/cli.md) for bounded WebSocket execution,
message formats, streaming output, and supported options.
