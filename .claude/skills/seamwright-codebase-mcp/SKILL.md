---
name: seamwright-codebase-mcp
description: Use before reading, planning, implementing or reviewing code under src/seamwright-mcp/, or any work on the MCP server, its access key, its origin and host checks, its port range, or how a control call reaches the interface over HTTP. Holds the crate's seams, the invariants every change must keep, the gotchas that are not obvious from the code, and where the tests are.
---

# Seamwright codebase: the MCP server

`seamwright-mcp` serves the control layer to other programs. It is headless and holds no interface type. Load `seamwright-codebase-core` first and `seamwright-codebase-cmd` (reference `control-layer.md`) for what it carries.

## Seams

- **What it implements.** `McpServer` implements `seamwright_cmd::control::server::RemoteServer`: `new_key` (32 random bytes as 64 hex digits), `start(key, ControlHandle)`, `stop`, `last_call`. It calls `control::json::functions` for the tool list and `request_from_json` and `ControlAnswer::to_json` for each call. It depends on `seamwright-cmd` only; the executable starts it.
- **Threads.** `start` binds 127.0.0.1 on the first free port of 47630 to 47639 on the caller's thread, then serves from a thread of its own with a one-thread tokio runtime. The range is a parameter of the crate-private `McpServer::start_in`, so tests that run together use ranges of their own. `stop` ends the accept loop, joins the thread and so frees the port; dropping the runtime closes every connection, which ends running calls.
- **One tool per function.** Each function of `functions()` is a `Tool` made by `Tool::new`. A call's answer is structured content (`ControlAnswer::to_json`) plus its text form; a picture adds an image block (PNG, base64). A `ControlError` is a tool error with its text. A call the program drops without answering is a tool error "Seamwright is closing or remote control was turned off".
- **Path.** Only `MCP_PATH` (`/mcp`, defined in `seamwright_cmd::control::server` and read by the preferences page through `endpoint_url`) is served; any other path is 404 after the key check.
- **Connection limits.** `Limits` (default 64 connections, 30 s idle) is a parameter of the crate-private `McpServer::start_limited`, so tests use short times. `serve` holds a tokio `Semaphore`: a connection accepted with no permit free is dropped (closed) at once, and each `serve_connection` holds its permit until its hyper connection ends. The idle close is hyper's `header_read_timeout` with a `TokioTimer`; hyper reads the next request head only while no call runs on the connection, so a call that runs longer than the idle time is not cut off.
- **Identity.** `get_info` names the server `Seamwright` with `CARGO_PKG_VERSION`.
- **The executable starts it.** `seamwright` depends on this crate and gives `McpServer::new()` to `ShellConfig::with_remote_server`; the preferences page decides when it runs (ui skill, `references/preferences-and-themes.md`). `McpServer::start` answers before the listener is ready for two failures it cannot know of: the runtime build and the `TcpListener::from_std` hand-over run in the server thread and are only logged.
- **Turned off or renewed.** The program stops the server first, so a remote caller sees a closed connection; the program's replies to its queued and running calls (refusals, at once) reach no one.

## Invariants

- **The key comes first.** Every request needs `Authorization: Bearer <key>`. `respond` checks it before rmcp sees the request, compares in time that depends only on the key's length, and answers 401 with an empty body. The key is never logged and no error text holds it.
- **No web page can call.** The rmcp config is `with_legacy_session_mode(false)`, `with_json_response(true)` and `enforce_origin_validation()` with no allowed origin, so any request with an `Origin` header gets 403 even with the key. rmcp's default loopback `Host` check stays on (DNS rebinding).
- **Calls are stateless.** No session is kept between requests, so a client needs no initialize call before a tool call.
- **A crashed caller's input comes up.** When a connection ends while one of its control calls has no answer, `serve_connection` calls `ControlHandle::release_held`. The call itself still runs to its answer, so a mouse or key call answered after that asks for a release again in `call_tool`. The count of unanswered calls per connection (`ConnectionCalls`) reaches `call_tool` through the request's extensions (`http::request::Parts`).

## Gotchas

- rmcp does not stop a running call when the caller's connection closes: the handler runs in a task of its own to its answer, whatever `RequestContext::ct` says. Release follows the end of the hyper connection, not the token.
- `ControlHandle::release_held` lets go of the held buttons and keys of every caller, because the program does not tell callers apart. `serve_connection` calls it when a connection ends with a call unanswered, so a second caller's held button is released then too; a caller that leaves between calls releases nothing at that moment.
- `last_call` counts authenticated requests at the HTTP level, not tool calls. `start_in` clears it, so the status bar's caller note shows only a caller that came in since the server last started (turned on or key renewed).
- The executable's log filter (`logging::level_filter`) lets only warnings and errors through from the `rmcp` target, because the library logs every connection and request at info level.
- A new direct dependency or a new allowed workspace edge needs the owner's consent; the crate-deps checker (`scripts/check-crate-deps.mjs`) lists the crate's one workspace edge, to `seamwright-cmd`.

## Tests

`src/seamwright-mcp/src/tests.rs` runs the server on loopback ports 47640 to 47799 (each test its own range) with a `std::net::TcpStream` client, and an `Interface` thread that plays the interface by answering the `ControlQueue`.
