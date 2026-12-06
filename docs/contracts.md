# Public contracts and 1.0 readiness

Status: **Living document** · Last reviewed: 2026-12-02 · Applies to 0.16.0+

`AGENTS.md` says the agent contract is public API: command names, JSON fields,
error codes and exit codes are versioned. This document turns that rule into a
list of surfaces, the test that freezes each one, and the policy for changing
them.

## 1. The promise, surface by surface

| Surface | Frozen artifact | Enforced by |
| --- | --- | --- |
| CLI command tree | subcommands, long/short flags, value arity, help text | `crates/lekima-cli/tests/contracts/cli-surface.json` via `capabilities --json` |
| `--json` envelope | `ok`; exactly one of `data` / `error{code,message}` | `output.rs::the_json_envelope_shape_is_frozen`, CLI integration tests |
| Exit codes | `0` success, `1` internal, `2` bad request, `3` unauthorized, `4` not found, `5` backend, `6` playback, `7` daemon, `8` unsupported | `output.rs::exit_codes_are_frozen` |
| IPC commands | every `type` tag and field name | `protocol.rs::every_command_tag_and_field_is_frozen` |
| IPC replies | every `type` tag and envelope field | `protocol.rs::every_reply_tag_and_envelope_field_is_frozen` |
| Error codes | the eight `snake_case` strings | `protocol.rs::error_codes_are_stable_strings` |
| Hook capabilities | the grantable command tags | `protocol.rs::hook_capability_list_is_frozen` |
| MCP tools | names, descriptions, `inputSchema`, annotations | `crates/lekima-cli/tests/contracts/mcp-tools.json` |
| HTTP routes | the nine documented paths | `serve.rs::every_documented_route_is_served` |
| HTTP commands | the `POST /v1/command` tags | `serve.rs::the_http_command_surface_is_frozen` |

Config keys are documented and strict-parsed (`deny_unknown_fields`), but a
golden config fixture is still missing; see §4. The hook *capability* list is
frozen; the hook event line schema is not yet.

Not promised: TUI layout, palette names beyond the documented set, log lines,
human-readable prose, the Rust API of the workspace crates, and anything marked
*internal* in the design docs.

## 2. Change policy

| Change | Kind | Rule |
| --- | --- | --- |
| New subcommand, flag, MCP tool, IPC command, HTTP route, config key | additive | Minor release. Unknown fields must stay ignored by clients. |
| New enum value (error code, hook event, command tag) | additive | Clients must handle unknown values generically; never assume an exhaustive set. |
| Rename/remove a flag, JSON field, command tag, error code or route | breaking | Major release after 1.0; before 1.0 a minor release with a CHANGELOG note. |
| Change an exit code number | breaking | Never. Scripts branch on these. |
| Repurpose an error code | breaking | Never. Add a new code instead. |
| Change help text | reviewable | Allowed in a minor, but it changes the golden file, so the diff is explicit. |

Deprecation, once the project is 1.0:

1. Mark the surface deprecated in `--help`, the docs and `CHANGELOG.md`.
2. Keep it working for at least two minor releases (or 90 days, whichever is
   longer). Prefer a hidden alias over a hard removal.
3. Remove it only in the next major.

Protocol skew:

- `hello` answers with `min(client_protocol, 2)`. A client that needs a newer
  protocol must refuse to proceed; unknown command tags produce `bad_request`.
- New commands are additive. Removing one requires a protocol bump and a
  compatibility path for the previous major.
- Clients ignore unknown JSON fields. The daemon never sends a field with a
  different meaning under the same name.

HTTP is the same contract over a second transport. Routes are unversioned
(`/v1`); adding a route or command tag is minor, changing the error-to-status
mapping is breaking. There is no `/v2` until a breaking change forces one.

## 3. Enforcing and blessing

The golden files under `crates/lekima-cli/tests/contracts/` are the contract.
When a change is intentional:

```bash
LEKIMA_BLESS=1 cargo test -p lekima --test cli
git diff crates/lekima-cli/tests/contracts/
```

Review the diff as if it were a migration guide: a renamed tool or a changed
schema is a user-visible break even if every test is green. Do not bless
unrelated churn in the same commit.

## 4. 1.0 readiness audit

| Area | State | Evidence / gap | Before 1.0 |
| --- | --- | --- | --- |
| CLI + JSON | ready | Golden surface, envelope, exit codes | — |
| IPC | ready | All tags/fields frozen; protocol 2 | — |
| MCP | ready | Golden tool catalogue | Pin the MCP protocol version in `docs/agents.md` |
| HTTP control | mostly ready | Routes and command tags frozen | Document the error → status mapping as contract; decide whether bearer tokens stay the only auth |
| Hooks | mostly ready | Capability list frozen | Freeze the event line schema (`HOOK PROTOCOL = 1`) with a fixture |
| Config | mostly ready | Strict parsing rejects typos | Add a golden `config.toml` fixture containing every documented key |
| Provider mapping | hardened | Proptest over arbitrary text and arbitrary JSON; hostile-input fixtures | Optional `cargo-fuzz` target for the frame decoder; not a blocker |
| Performance | unproven | Budgets in `system-design.md` §13 are design targets, not CI gates | Add a `hyperfine` cold-start job and a frame-timing test, or label the budgets as aspirational |
| Rust APIs | open | All nine workspace crates are published to crates.io, so their APIs are visible | Decide: either declare them "published for `cargo install`, not a supported SDK" in each crate's docs, or stop publishing the internals |
| Docs truth | drift | This slice fixes stale theme counts and backlog claims | Keep the "last reviewed" dates honest |
| Platforms | decided | macOS + Linux only (ADR-013); Windows is a non-goal | — |

The Rust API question is the only decision that could change the release shape:
if the workspace crates are not an SDK, 1.0 is purely about the binary and the
wire surfaces above. The recommendation is to state that explicitly rather than
freeze nine crate APIs by accident.

## 5. Definition of 1.0

Must be true:

- Every surface in §1 has a green test on macOS and Linux.
- No open "breaking next" item in `CHANGELOG.md` and no deprecated surface
  without a removal plan.
- `docs/agents.md`, `docs/http.md` and `docs/contracts.md` agree about the
  envelope, error codes and exit codes.
- A cold install reaches first sound within the documented 30 seconds on both
  platforms, measured once per release.
- The 1.0 release notes name the supported surfaces and the non-goals.

Can ship after 1.0 (additive only): more MCP tools, richer playlist editing,
new themes, new HTTP routes, `cargo-fuzz` hardening.
