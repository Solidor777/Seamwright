// SPDX-License-Identifier: GPL-3.0-only
//! An end-to-end test of remote control: the real MCP server, over HTTP, drives the real window
//! shell. A caller on a thread of its own draws a piece, adds a sphere, pins the cloth to it and
//! presses Simulate with simulated mouse and key calls, while the test thread runs the window's
//! frames.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use seamwright_mcp::McpServer;
use seamwright_ui::{AppDirs, ShellApp, ShellConfig};
use serde_json::{Value, json};

/// The access key stored in the test profile's preferences; synthetic.
const KEY: &str = "e2e-test-key-0123";

/// The longest the whole test may run, in seconds.
const LIMIT_S: u64 = 120;

/// A fresh, empty folder under the workspace's temporary folder, for the profile of one test.
///
/// The name holds the process id, the time this process made its first folder (in nanoseconds
/// since the Unix epoch) and a counter, so a later process that gets the same process id never
/// meets this process's files.
fn scratch_dir() -> ScratchDir {
    /// The number of the next folder this process makes.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    /// The time this process made its first folder.
    static STARTED: OnceLock<u128> = OnceLock::new();
    let started = *STARTED.get_or_init(|| {
        let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH);
        since_epoch.map_or(0, |elapsed| elapsed.as_nanos())
    });
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let temp = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("temp");
    std::fs::create_dir_all(&temp).unwrap();
    let dir = temp.join(format!("seamwright-{}-{started}-{n}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    ScratchDir(dir)
}

/// A scratch folder that moves itself to the recycle bin when it is dropped.
struct ScratchDir(PathBuf);

impl Drop for ScratchDir {
    fn drop(&mut self) {
        trash::delete(&self.0).ok();
    }
}

/// Writes the preferences file of a profile under `root` with remote control on and kept on, the
/// default navigation and the access key [`KEY`].
fn write_preferences(root: &Path) {
    let dirs = AppDirs::at(root);
    std::fs::create_dir_all(&dirs.config).unwrap();
    let plain = |button: &str| {
        json!({
            "button": button, "command": false, "control": false, "alt": false,
            "shift": false, "held_key": null
        })
    };
    let body = json!({
        "format": "seamwright-preferences",
        "version": 1,
        "theme": "dark",
        "language": "en",
        "units": { "length": "mm", "angle": "deg" },
        "keymap": { "bound": [], "unbound": [] },
        "navigation": {
            "pan": plain("middle"), "zoom": null, "orbit": plain("secondary"),
            "wheel": "zoom", "orbit_side_switches_free": false
        },
        "resume_simulation": false,
        "simulation_mode": "normal",
        "remote": { "on": true, "keep_on": true, "key": KEY },
    });
    let text = serde_json::to_string_pretty(&body).unwrap();
    std::fs::write(dirs.config.join("preferences.json"), text).unwrap();
}

/// Removes chunked transfer framing from `raw`.
fn dechunk(raw: &str) -> String {
    let mut rest = raw;
    let mut out = String::new();
    while let Some((size, after)) = rest.split_once("\r\n") {
        let size = usize::from_str_radix(size.trim(), 16).expect("a chunk size");
        if size == 0 {
            break;
        }
        out.push_str(&after[..size]);
        rest = &after[size + 2..];
    }
    out
}

/// One HTTP answer: its status and its body with any chunked framing removed.
struct Reply {
    /// The status code.
    status: u16,
    /// The body.
    body: String,
}

/// Posts `body` to the server at `address`, with the access key `key` when there is one, and
/// reads the whole answer; the server closes the connection after it.
fn post(address: SocketAddr, key: Option<&str>, body: &Value) -> Reply {
    let mut stream = TcpStream::connect(address).expect("the server listens");
    stream
        .set_read_timeout(Some(Duration::from_secs(LIMIT_S)))
        .unwrap();
    let body = body.to_string();
    let mut text = format!(
        "POST /mcp HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\n",
        body.len()
    );
    if let Some(key) = key {
        text.push_str(&format!("Authorization: Bearer {key}\r\n"));
    }
    text.push_str("\r\n");
    text.push_str(&body);
    stream.write_all(text.as_bytes()).unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).expect("the server answers");
    let raw = String::from_utf8(raw).expect("text");
    let (head, body) = raw.split_once("\r\n\r\n").expect("a header block");
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    let chunked = head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked");
    Reply {
        status,
        body: if chunked {
            dechunk(body)
        } else {
            body.to_owned()
        },
    }
}

/// A caller of the server: the calls of a script or a mod.
struct Caller {
    /// Where the server listens.
    address: SocketAddr,
}

impl Caller {
    /// The structured answer of the tool `name` given `arguments`. Fails the test when the call
    /// is refused.
    fn data(&self, name: &str, arguments: Value) -> Value {
        let request = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        });
        let reply = post(self.address, Some(KEY), &request);
        assert_eq!(reply.status, 200, "{name}: {}", reply.body);
        let answer: Value = serde_json::from_str(&reply.body).unwrap();
        let result = &answer["result"];
        assert_ne!(
            result["isError"],
            json!(true),
            "{name} {arguments}: {answer}"
        );
        result["structuredContent"].clone()
    }

    /// The named controls of the window.
    fn controls(&self) -> Vec<Value> {
        let answer = self.data("list_controls", json!({}));
        answer["controls"].as_array().unwrap().clone()
    }

    /// The centre of the enabled control named `name` that `pick` accepts, in points.
    fn centre(&self, name: &str, pick: impl Fn(&Value) -> bool) -> [f64; 2] {
        let controls = self.controls();
        let control = controls
            .iter()
            .find(|c| c["name"] == name && c["enabled"] == true && pick(c))
            .unwrap_or_else(|| panic!("no enabled control named {name}"));
        let rect: Vec<f64> = control["rect"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        [rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0]
    }

    /// Clicks at `at`.
    fn click(&self, at: [f64; 2]) {
        self.data("mouse", json!({ "click": { "at": at } }));
    }

    /// Clicks the enabled control named `name`.
    fn press(&self, name: &str) {
        self.click(self.centre(name, |_| true));
    }

    /// Where the window shows `place`, in points. Fails the test when it is not in the window.
    fn find(&self, place: Value) -> [f64; 2] {
        let found = self.data("find_point", place.clone());
        assert!(
            found["state"] != "outside" && found["state"] != "hidden",
            "{place}: {found}"
        );
        let at = found["at"].as_array().expect("a position");
        [at[0].as_f64().unwrap(), at[1].as_f64().unwrap()]
    }

    /// Types `value` into the field named `name` and confirms it.
    fn type_into(&self, name: &str, value: f64) {
        self.press(name);
        self.data("keys", json!({ "press": "Mod+A" }));
        self.data("keys", json!({ "type": value.to_string() }));
        self.data("keys", json!({ "press": "Enter" }));
    }

    /// The project's objects of `kind`.
    fn objects(&self, kind: &str) -> Vec<Value> {
        let project = self.data("read_project", json!({}));
        let all = project["objects"].as_array().unwrap();
        all.iter().filter(|o| o["kind"] == kind).cloned().collect()
    }
}

/// What the caller saw.
struct Seen {
    /// The number of pieces, spheres and pins at the end.
    counts: (usize, usize, usize),
    /// The simulated time at the end, in seconds.
    time_s: f64,
    /// The stored cloth's vertex positions once the run had started and after it ran on.
    cloth: (Value, Value),
    /// The status of a call with a wrong access key.
    wrong_key_status: u16,
}

/// Draws a rectangle piece, adds a sphere, pins a corner of the cloth to it and simulates, as a
/// person would, with mouse and key calls only.
fn play(address: SocketAddr) -> Seen {
    let caller = Caller { address };
    let wrong = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} });
    let wrong_key_status = post(address, Some("wrong-key"), &wrong).status;

    caller.press("Rectangle Piece");
    let from = caller.find(json!({ "pattern": [-150.0, 150.0] }));
    let to = caller.find(json!({ "pattern": [150.0, -150.0] }));
    caller.data("mouse", json!({ "move": { "at": from } }));
    caller.data("mouse", json!({ "press": { "at": from } }));
    for step in 1..=5 {
        let k = f64::from(step) / 5.0;
        let at = [
            from[0] + (to[0] - from[0]) * k,
            from[1] + (to[1] - from[1]) * k,
        ];
        caller.data("mouse", json!({ "move": { "at": at } }));
    }
    caller.data("mouse", json!({ "release": { "at": to } }));
    let piece = caller.objects("pattern.piece")[0]["id"].clone();

    caller.press("3D View");
    caller.type_into("3D position Y", 350.0);
    caller.press("Piece");
    caller.press("Add Primitive");
    let item = caller.centre("Add Sphere", |c| c["rect"][2].as_f64().unwrap() > 50.0);
    caller.click(item);
    caller.type_into("Position X", -290.0);
    caller.type_into("Position Y", 430.0);
    caller.type_into("Position Z", 250.0);

    let cloth_at = |at: [f64; 2]| json!({ "cloth": { "piece": piece, "at": at } });
    caller.data("mouse", json!({ "move": { "at": [650.0, 350.0] } }));
    for _ in 0..40 {
        let left = caller.find(cloth_at([-150.0, 0.0]));
        let right = caller.find(cloth_at([150.0, 0.0]));
        if right[0] - left[0] > 200.0 {
            break;
        }
        let wheel = json!({ "wheel": { "at": [650.0, 350.0], "by": [0.0, 12.0] } });
        caller.data("mouse", wheel);
    }

    caller.press("Pin Tool");
    let corner = caller.find(cloth_at([-150.0, 150.0]));
    caller.click([corner[0] + 3.0, corner[1] + 3.0]);
    caller.click(caller.find(json!({ "world": [-185.0, 490.0, 338.0] })));
    caller.press("Pin Tool");

    caller.press("Simulate");
    caller.data("wait", json!({ "until": { "seconds": 1 } }));
    caller.press("Simulate");
    let before = caller.objects("sim.cloth")[0]["values"]["positions"].clone();
    caller.press("Simulate");
    caller.data("wait", json!({ "until": { "seconds": 3 } }));
    let time_s = caller.data("read_project", json!({}))["simulation"]["time_s"]
        .as_f64()
        .unwrap();
    caller.press("Simulate");
    let after = caller.objects("sim.cloth")[0]["values"]["positions"].clone();
    Seen {
        counts: (
            caller.objects("pattern.piece").len(),
            caller.objects("scene.sphere").len(),
            caller.objects("sim.pin").len(),
        ),
        time_s,
        cloth: (before, after),
        wrong_key_status,
    }
}

/// A caller that finds the server's address in the status bar draws pins and simulates over
/// HTTP; a call with a wrong access key is refused.
#[test]
fn a_caller_draws_pins_and_simulates_over_mcp() {
    let scratch = scratch_dir();
    write_preferences(&scratch.0);
    let config =
        ShellConfig::new(AppDirs::at(&scratch.0)).with_remote_server(Box::new(McpServer::new()));
    let app = ShellApp::new(config).unwrap();
    let mut harness = Harness::builder()
        .with_size([1280.0, 800.0])
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(|ui, app: &mut ShellApp| app.frame(ui), app);
    harness.step();
    let status = harness
        .query_by_label_contains("Remote control on (")
        .expect("the status bar shows the address");
    let label = status.accesskit_node().value().unwrap().to_owned();
    let address: SocketAddr = label
        .split(['(', ')'])
        .nth(1)
        .unwrap()
        .parse()
        .expect("an address");

    let caller = thread::spawn(move || play(address));
    let started = Instant::now();
    while !caller.is_finished() {
        assert!(
            started.elapsed().as_secs() < LIMIT_S,
            "the caller is still at work"
        );
        harness.step();
        thread::sleep(Duration::from_millis(1));
    }
    let seen = caller.join().expect("the caller finished");
    let (pieces, spheres, pins) = seen.counts;
    let (cloth_before, cloth_after) = seen.cloth;
    assert_eq!((pieces, spheres, pins), (1, 1, 1));
    assert!(seen.time_s > 0.0 && cloth_after != cloth_before);
    assert_eq!(seen.wrong_key_status, 401);
}
