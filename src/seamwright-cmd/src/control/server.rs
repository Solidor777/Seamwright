// SPDX-License-Identifier: GPL-3.0-only
//! The seam a remote server plugs into: it accepts calls from other programs, checks an access
//! key and forwards each call through a `ControlHandle`.

use std::net::SocketAddr;
use std::time::Instant;

use super::ControlHandle;

/// The only path a remote server answers, as written after the host and port of its address.
pub const MCP_PATH: &str = "/mcp";

/// The address a caller connects to for a server listening on `address`, for example
/// `http://127.0.0.1:47630/mcp`.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::control::server::endpoint_url;
///
/// let address = "127.0.0.1:47630".parse().unwrap();
/// assert_eq!(endpoint_url(address), "http://127.0.0.1:47630/mcp");
/// ```
pub fn endpoint_url(address: SocketAddr) -> String {
    format!("http://{address}{MCP_PATH}")
}

/// A server that carries control calls from other programs.
///
/// # Examples
///
/// ```
/// # use std::net::SocketAddr;
/// # use std::time::Instant;
/// # use seamwright_cmd::control::{ControlHandle, control_channel};
/// # use seamwright_cmd::control::server::{RemoteServer, RemoteServerError};
/// # struct Fixed;
/// # impl RemoteServer for Fixed {
/// #     fn new_key(&self) -> Result<String, RemoteServerError> { Ok("key".into()) }
/// #     fn start(&mut self, _key: &str, _calls: ControlHandle) -> Result<SocketAddr, RemoteServerError> {
/// #         Ok("127.0.0.1:4000".parse().unwrap())
/// #     }
/// #     fn stop(&mut self) {}
/// #     fn last_call(&self) -> Option<Instant> { None }
/// # }
/// let mut server = Fixed;
/// assert!(server.last_call().is_none());
/// ```
pub trait RemoteServer {
    /// Makes a new access key, replacing the old one, and returns it.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::net::SocketAddr;
    /// # use std::time::Instant;
    /// # use seamwright_cmd::control::{ControlHandle, control_channel};
    /// # use seamwright_cmd::control::server::{RemoteServer, RemoteServerError};
    /// # struct Fixed;
    /// # impl RemoteServer for Fixed {
    /// #     fn new_key(&self) -> Result<String, RemoteServerError> { Ok("key".into()) }
    /// #     fn start(&mut self, _key: &str, _calls: ControlHandle) -> Result<SocketAddr, RemoteServerError> {
    /// #         Ok("127.0.0.1:4000".parse().unwrap())
    /// #     }
    /// #     fn stop(&mut self) {}
    /// #     fn last_call(&self) -> Option<Instant> { None }
    /// # }
    /// assert_eq!(Fixed.new_key().unwrap(), "key");
    /// ```
    fn new_key(&self) -> Result<String, RemoteServerError>;

    /// Starts serving on a free local port. A call must carry `key`; each call is forwarded
    /// through `calls`. Returns the address the server listens on.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::net::SocketAddr;
    /// # use std::time::Instant;
    /// # use seamwright_cmd::control::{ControlHandle, control_channel};
    /// # use seamwright_cmd::control::server::{RemoteServer, RemoteServerError};
    /// # struct Fixed;
    /// # impl RemoteServer for Fixed {
    /// #     fn new_key(&self) -> Result<String, RemoteServerError> { Ok("key".into()) }
    /// #     fn start(&mut self, _key: &str, _calls: ControlHandle) -> Result<SocketAddr, RemoteServerError> {
    /// #         Ok("127.0.0.1:4000".parse().unwrap())
    /// #     }
    /// #     fn stop(&mut self) {}
    /// #     fn last_call(&self) -> Option<Instant> { None }
    /// # }
    /// let (handle, _queue) = control_channel();
    /// let address = Fixed.start("key", handle).unwrap();
    /// assert_eq!(address.port(), 4000);
    /// ```
    fn start(&mut self, key: &str, calls: ControlHandle) -> Result<SocketAddr, RemoteServerError>;

    /// Stops serving and returns once the port is free.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::net::SocketAddr;
    /// # use std::time::Instant;
    /// # use seamwright_cmd::control::{ControlHandle, control_channel};
    /// # use seamwright_cmd::control::server::{RemoteServer, RemoteServerError};
    /// # struct Fixed;
    /// # impl RemoteServer for Fixed {
    /// #     fn new_key(&self) -> Result<String, RemoteServerError> { Ok("key".into()) }
    /// #     fn start(&mut self, _key: &str, _calls: ControlHandle) -> Result<SocketAddr, RemoteServerError> {
    /// #         Ok("127.0.0.1:4000".parse().unwrap())
    /// #     }
    /// #     fn stop(&mut self) {}
    /// #     fn last_call(&self) -> Option<Instant> { None }
    /// # }
    /// let mut server = Fixed;
    /// server.stop();
    /// ```
    fn stop(&mut self);

    /// When the last call since the last `start` came in; the current time while a call is
    /// running, and none until a call comes in.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::net::SocketAddr;
    /// # use std::time::Instant;
    /// # use seamwright_cmd::control::{ControlHandle, control_channel};
    /// # use seamwright_cmd::control::server::{RemoteServer, RemoteServerError};
    /// # struct Fixed;
    /// # impl RemoteServer for Fixed {
    /// #     fn new_key(&self) -> Result<String, RemoteServerError> { Ok("key".into()) }
    /// #     fn start(&mut self, _key: &str, _calls: ControlHandle) -> Result<SocketAddr, RemoteServerError> {
    /// #         Ok("127.0.0.1:4000".parse().unwrap())
    /// #     }
    /// #     fn stop(&mut self) {}
    /// #     fn last_call(&self) -> Option<Instant> { None }
    /// # }
    /// assert!(Fixed.last_call().is_none());
    /// ```
    fn last_call(&self) -> Option<Instant>;
}

/// Why a server could not start or make a key.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::control::server::RemoteServerError;
///
/// let error = RemoteServerError::NoFreePort { first: 1, last: 2 };
/// assert_eq!(error.to_string(), "no free port from 1 to 2");
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RemoteServerError {
    /// Every port from `first` to `last` is in use.
    #[error("no free port from {first} to {last}")]
    NoFreePort {
        /// The first port tried.
        first: u16,
        /// The last port tried.
        last: u16,
    },
    /// The server failed for another reason.
    #[error("{0}")]
    Failed(String),
}
