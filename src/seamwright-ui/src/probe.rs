// SPDX-License-Identifier: GPL-3.0-only
//! A local server that answers MCP tool calls by driving the window through the inspection plugin.
//! It listens on 127.0.0.1 only and runs when the environment names a port.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, ViewportCommand, ViewportId};
use egui_inspection::{InspectionPlugin, Request, Response};
use hyper_util::rt::TokioIo;
use hyper_util::service::TowerToHyperService;
use rmcp::ErrorData;
use rmcp::ServerHandler;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, JsonObject,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use serde_json::{Value, json};

/// The environment variable that names the port to listen on.
const PORT_VARIABLE: &str = "SEAMWRIGHT_PROBE_PORT";

/// The environment variable that names the window's top left corner, as `x,y` logical points.
const POSITION_VARIABLE: &str = "SEAMWRIGHT_PROBE_POS";

/// The longest a tool call waits for the window to answer.
const ANSWER_LIMIT: Duration = Duration::from_secs(20);

#[cfg(test)]
mod tests;

/// The port to listen on, when the environment names one.
pub(crate) fn port_from_environment() -> Option<u16> {
    std::env::var(PORT_VARIABLE).ok()?.trim().parse().ok()
}

/// Where the window should open, when the environment names a place.
pub(crate) fn position_from_environment() -> Option<Pos2> {
    let text = std::env::var(POSITION_VARIABLE).ok()?;
    let (x, y) = text.split_once(',')?;
    Some(Pos2::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// Registers the inspection plugin on `ctx` and serves MCP on 127.0.0.1 at `port` from a thread of
/// its own.
pub(crate) fn start(ctx: &Context, port: u16) {
    ctx.add_plugin(InspectionPlugin::new(Some("probe".to_owned())));
    let ctx = ctx.clone();
    let spawned = std::thread::Builder::new()
        .name("probe-server".to_owned())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build();
            match runtime {
                Ok(runtime) => runtime.block_on(serve(ctx, port)),
                Err(error) => tracing::error!("the probe runtime failed: {error}"),
            }
        });
    if let Err(error) = spawned {
        tracing::error!("the probe thread did not start: {error}");
    }
}

/// The lines the server keeps for the caller to read back.
type Journal = Arc<Mutex<Vec<String>>>;

/// Adds one line, stamped with the milliseconds since the server started.
fn note(journal: &Journal, started: Instant, text: &str) {
    if let Ok(mut lines) = journal.lock() {
        lines.push(format!(
            "{:.1} ms {text}",
            started.elapsed().as_secs_f64() * 1000.0
        ));
    }
}

/// Accepts connections until the process ends.
async fn serve(ctx: Context, port: u16) {
    let started = Instant::now();
    let journal: Journal = Arc::default();
    let listener = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
        Ok(listener) => listener,
        Err(error) => {
            tracing::error!("the probe port {port} is not free: {error}");
            return;
        }
    };
    let make = {
        let journal = Arc::clone(&journal);
        move || {
            Ok(Probe {
                ctx: ctx.clone(),
                journal: Arc::clone(&journal),
                started,
            })
        }
    };
    let service = StreamableHttpService::new(
        make,
        Arc::new(LocalSessionManager::default()),
        StreamableHttpServerConfig::default(),
    );
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        let service = TowerToHyperService::new(service.clone());
        let journal = Arc::clone(&journal);
        tokio::spawn(async move {
            note(&journal, started, "connection opened");
            let served = hyper::server::conn::http1::Builder::new()
                .serve_connection(TokioIo::new(stream), service)
                .await;
            note(
                &journal,
                started,
                &format!("connection ended {}", served.is_ok()),
            );
        });
    }
}

/// The handler of one MCP session.
struct Probe {
    /// The window's context.
    ctx: Context,
    /// The lines the `journal` tool returns.
    journal: Journal,
    /// When the server started.
    started: Instant,
}

/// Notes a line when dropped, so a call that is cut short leaves a trace.
struct DropNote {
    /// Where the line goes.
    journal: Journal,
    /// When the server started.
    started: Instant,
    /// The line.
    text: String,
}

impl Drop for DropNote {
    fn drop(&mut self) {
        note(&self.journal, self.started, &self.text);
    }
}

/// Sends one request to the inspection plugin and waits for its answer.
async fn ask(ctx: &Context, request: Request) -> Result<Response, String> {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let registered = ctx.with_plugin::<InspectionPlugin, _>(|plugin| {
        plugin.submit(request, move |response| {
            let _ = sender.send(response);
        });
    });
    if registered.is_none() {
        return Err("the plugin is not registered".to_owned());
    }
    ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::RequestPaintWhileHidden);
    match tokio::time::timeout(ANSWER_LIMIT, receiver).await {
        Ok(Ok(Response::Error { message })) => Err(message),
        Ok(Ok(response)) => Ok(response),
        Ok(Err(_)) => Err("the answer was dropped".to_owned()),
        Err(_) => Err("no answer within the limit".to_owned()),
    }
}

/// A text result.
fn text(text: impl Into<String>) -> Result<CallToolResponse, ErrorData> {
    Ok(CallToolResult::success(vec![ContentBlock::text(text)]).into())
}

/// A failed result with a reason.
fn failure(reason: impl Into<String>) -> Result<CallToolResponse, ErrorData> {
    Ok(CallToolResult::error(vec![ContentBlock::text(reason)]).into())
}

/// One tool: its name, what it does and the arguments it reads.
fn tool(name: &'static str, description: &'static str) -> Tool {
    let schema = match json!({ "type": "object" }) {
        Value::Object(map) => map,
        _ => JsonObject::new(),
    };
    Tool::new(name, description, Arc::new(schema))
}

/// A number argument, or `fallback`.
fn number(arguments: &JsonObject, name: &str, fallback: f64) -> f64 {
    arguments
        .get(name)
        .and_then(Value::as_f64)
        .unwrap_or(fallback)
}

/// The modifiers an event names.
fn modifiers_of(item: &Value) -> Modifiers {
    let held = |name: &str| item.get(name).and_then(Value::as_bool).unwrap_or(false);
    Modifiers {
        alt: held("alt"),
        ctrl: held("ctrl"),
        shift: held("shift"),
        mac_cmd: false,
        command: held("ctrl"),
    }
}

/// The egui event an item of the `events` argument stands for.
fn event_of(item: &Value) -> Option<Event> {
    let at = || {
        let x = item.get("x")?.as_f64()? as f32;
        let y = item.get("y")?.as_f64()? as f32;
        Some(Pos2::new(x, y))
    };
    let pressed = item.get("pressed").and_then(Value::as_bool).unwrap_or(true);
    match item.get("type")?.as_str()? {
        "move" => Some(Event::PointerMoved(at()?)),
        "button" => Some(Event::PointerButton {
            pos: at()?,
            button: PointerButton::Primary,
            pressed,
            modifiers: modifiers_of(item),
        }),
        "key" => Some(Event::Key {
            key: Key::from_name(item.get("key")?.as_str()?)?,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: modifiers_of(item),
        }),
        "text" => Some(Event::Text(item.get("text")?.as_str()?.to_owned())),
        _ => None,
    }
}

/// The nodes of a tree update that have a name or a place, as JSON.
fn controls_of(response: Response) -> Result<Value, String> {
    let Response::Tree {
        step,
        pixels_per_point,
        accesskit,
    } = response
    else {
        return Err("not a tree".to_owned());
    };
    let nodes: Vec<Value> = accesskit
        .map(|update| {
            update
                .nodes
                .iter()
                .filter_map(|(_, node)| {
                    let label = node.label().map(str::to_owned)?;
                    let bounds = node.bounds()?;
                    Some(json!({
                        "role": format!("{:?}", node.role()),
                        "label": label,
                        "x0": bounds.x0,
                        "y0": bounds.y0,
                        "x1": bounds.x1,
                        "y1": bounds.y1,
                        "disabled": node.is_disabled(),
                    }))
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({ "step": step, "pixels_per_point": pixels_per_point, "controls": nodes }))
}

impl ServerHandler for Probe {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(vec![
            tool("empty", "Answers at once with nothing in it."),
            tool("controls", "Every named control on screen with its place."),
            tool(
                "picture",
                "The window as a PNG. Optional: path, to also write the file.",
            ),
            tool("events", "Feeds a list of input events into one frame."),
            tool(
                "window",
                "Reads the window state; optional minimized sets it.",
            ),
            tool(
                "frames",
                "Counts the frames that run with and without a paint-while-hidden request.",
            ),
            tool("slow", "Waits for seconds and notes when it is cut short."),
            tool("journal", "The lines the server noted."),
        ]))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments = request.arguments.unwrap_or_default();
        match request.name.as_ref() {
            "empty" => text("ok"),
            "controls" => match ask(&self.ctx, Request::GetTree).await.and_then(controls_of) {
                Ok(value) => text(value.to_string()),
                Err(reason) => failure(reason),
            },
            "picture" => {
                let request = Request::GetScreenshot {
                    pixels_per_point: Some(1.0),
                };
                match ask(&self.ctx, request).await {
                    Ok(Response::Screenshot(png)) => {
                        if let Some(path) = arguments.get("path").and_then(Value::as_str)
                            && let Err(error) = std::fs::write(path, &png.bytes)
                        {
                            return failure(format!("the file was not written: {error}"));
                        }
                        let data = base64::engine::general_purpose::STANDARD.encode(&png.bytes);
                        Ok(
                            CallToolResult::success(vec![ContentBlock::image(data, "image/png")])
                                .into(),
                        )
                    }
                    Ok(_) => failure("not a picture"),
                    Err(reason) => failure(reason),
                }
            }
            "events" => {
                let items = arguments.get("events").and_then(Value::as_array);
                let events: Vec<Event> = items
                    .map(|items| items.iter().filter_map(event_of).collect())
                    .unwrap_or_default();
                match ask(&self.ctx, Request::ApplyEvents { events }).await {
                    Ok(_) => text("done"),
                    Err(reason) => failure(reason),
                }
            }
            "window" => {
                if let Some(minimized) = arguments.get("minimized").and_then(Value::as_bool) {
                    self.ctx
                        .send_viewport_cmd(ViewportCommand::Minimized(minimized));
                    self.ctx.send_viewport_cmd_to(
                        ViewportId::ROOT,
                        ViewportCommand::RequestPaintWhileHidden,
                    );
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
                let state = self.ctx.input(|input| {
                    let viewport = input.viewport();
                    json!({
                        "minimized": viewport.minimized,
                        "focused": viewport.focused,
                        "outer": viewport.outer_rect.map(|r| [r.min.x, r.min.y, r.max.x, r.max.y]),
                        "inner": viewport.inner_rect.map(|r| [r.min.x, r.min.y, r.max.x, r.max.y]),
                        "pixels_per_point": input.pixels_per_point,
                    })
                });
                text(state.to_string())
            }
            "frames" => {
                let wait = Duration::from_millis(number(&arguments, "milliseconds", 500.0) as u64);
                let before_idle = self.ctx.cumulative_pass_nr();
                tokio::time::sleep(wait).await;
                let after_idle = self.ctx.cumulative_pass_nr();
                self.ctx.send_viewport_cmd_to(
                    ViewportId::ROOT,
                    ViewportCommand::RequestPaintWhileHidden,
                );
                tokio::time::sleep(wait).await;
                let after_request = self.ctx.cumulative_pass_nr();
                text(
                    json!({
                        "frames_without_request": after_idle - before_idle,
                        "frames_with_request": after_request - after_idle,
                    })
                    .to_string(),
                )
            }
            "slow" => {
                let seconds = number(&arguments, "seconds", 10.0);
                let _guard = DropNote {
                    journal: Arc::clone(&self.journal),
                    started: self.started,
                    text: "slow call dropped".to_owned(),
                };
                note(&self.journal, self.started, "slow call started");
                tokio::select! {
                    () = tokio::time::sleep(Duration::from_secs_f64(seconds)) => {
                        note(&self.journal, self.started, "slow call finished");
                        text("finished")
                    }
                    () = context.ct.cancelled() => {
                        note(&self.journal, self.started, "slow call token cancelled");
                        failure("cancelled")
                    }
                }
            }
            "journal" => {
                let lines = self
                    .journal
                    .lock()
                    .map(|lines| lines.clone())
                    .unwrap_or_default();
                text(lines.join("\n"))
            }
            other => failure(format!("no tool named {other}")),
        }
    }
}
