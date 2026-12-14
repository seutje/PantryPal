# 0016 — Opt-in local MCP access

Accepted 2026-12-14 at the owner's request.

Launch the existing binary with `--mcp` to serve one trusted client over
newline-delimited JSON-RPC on stdin/stdout. Support the
[MCP initialization handshake](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle)
and [tools](https://modelcontextprotocol.io/specification/2025-11-25/server/tools).
Use a sequential request loop, bounded input, one response per request, and
exit on EOF. This avoids a listening server, a second installation and an AI
dependency. The desktop continues to work independently.

Map a fixed registry to the same typed Rust commands, deriving input schemas
with the already locked schemars 0.8. Use per-variant camelCase field renaming
so schema generation and Serde agree for tagged operations. Keep the Tauri
event loop and a hidden blank clipboard owner for native operations. Skip
frontend startup and IPC registration in this mode. Recipe websites retain
the existing navigation, profile and extraction restrictions.

The process owner trusts the client with household data and write access.
The client is responsible for obtaining human permission before supplying
confirmation flags. Tool descriptions and annotations guide clients but do
not authenticate a human. Keep client approvals enabled. Treat imported
content as untrusted. No generic SQL, paths, scripts, proxy or credentials
are exposed.

Both processes use the existing per-user database. SQLite transactions and
revision checks still apply. The desktop has no cross-process invalidation
and some catalog edits replace whole records. Avoid concurrent editors and
reopen the desktop after an agent session. Stop all other instances for
restores and updates.
