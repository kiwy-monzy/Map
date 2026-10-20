//! WebRTC signaling + rooms over WebSocket on the main server port (5887).
//!
//! This is the shared backbone every client uses:
//!   * the browser/Tauri webview video tabs (browser `RTCPeerConnection`), and
//!   * the native egui client (libp2p-webrtc) — both exchange SDP/ICE through
//!     the `/rtc/ws` relay and discover each other via rooms.
//!
//! The server never touches media; it only relays signaling messages and tracks
//! room membership (so the admin can see who is in which room). It also exposes
//! ICE configuration (`/rtc/config`) and runs a tiny STUN responder so a fully
//! offline LAN still gets reflexive candidates.
//!
//! Message protocol (JSON, both directions):
//!   client→server: join{room,name?} · leave · signal{to,data} · chat{text} · invite{to,room}
//!   server→client: welcome{conn,peer} · room{room,members[]} · peer-joined · peer-left
//!                  · signal{from,data} · chat{from,name,text} · invite{from,room} · error{message}

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use futures::{SinkExt, StreamExt};
use salvo::prelude::*;
use salvo::websocket::{Message, WebSocket, WebSocketUpgrade};
use serde::Serialize;
use serde_json::{json, Value};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use uuid::Uuid;

type Tx = UnboundedSender<Message>;

struct Member {
    peer_id: String,
    name: String,
    room: Option<String>,
    tx: Tx,
}

#[derive(Default)]
pub struct RtcHub {
    members: Mutex<HashMap<String, Member>>,       // conn id -> member
    rooms: Mutex<HashMap<String, HashSet<String>>>, // room id -> set of conn ids
}

static HUB: OnceLock<RtcHub> = OnceLock::new();
pub fn hub() -> &'static RtcHub {
    HUB.get_or_init(RtcHub::default)
}

/// One room's membership, for the admin view / API.
#[derive(Serialize)]
pub struct RoomView {
    pub room: String,
    pub members: Vec<MemberView>,
}

#[derive(Serialize, Clone)]
pub struct MemberView {
    pub conn: String,
    pub peer: String,
    pub name: String,
}

impl RtcHub {
    fn add(&self, conn: &str, peer: &str, name: &str, tx: Tx) {
        self.members.lock().unwrap().insert(
            conn.to_string(),
            Member {
                peer_id: peer.to_string(),
                name: name.to_string(),
                room: None,
                tx,
            },
        );
    }

    fn remove(&self, conn: &str) {
        let room = self
            .members
            .lock()
            .unwrap()
            .remove(conn)
            .and_then(|m| m.room);
        if let Some(room) = room {
            self.depart(conn, &room);
        }
    }

    fn join(&self, conn: &str, room: &str) {
        // Leave any previous room first.
        if let Some(prev) = self
            .members
            .lock()
            .unwrap()
            .get(conn)
            .and_then(|m| m.room.clone())
        {
            if prev != room {
                self.depart(conn, &prev);
            }
        }
        if let Some(m) = self.members.lock().unwrap().get_mut(conn) {
            m.room = Some(room.to_string());
        }
        self.rooms
            .lock()
            .unwrap()
            .entry(room.to_string())
            .or_default()
            .insert(conn.to_string());
    }

    /// Remove a conn from a room and broadcast `peer-left`. Drops empty rooms.
    fn depart(&self, conn: &str, room: &str) {
        let mut rooms = self.rooms.lock().unwrap();
        if let Some(set) = rooms.get_mut(room) {
            set.remove(conn);
            if set.is_empty() {
                rooms.remove(room);
            }
        }
        drop(rooms);
        if let Some(m) = self.members.lock().unwrap().get_mut(conn) {
            m.room = None;
        }
        let (peer, name) = self
            .members
            .lock()
            .unwrap()
            .get(conn)
            .map(|m| (m.peer_id.clone(), m.name.clone()))
            .unwrap_or_default();
        self.broadcast(
            room,
            conn,
            &json!({"type":"peer-left","conn":conn,"peer":peer,"name":name}),
            true,
        );
    }

    fn room_members(&self, room: &str) -> Vec<MemberView> {
        let rooms = self.rooms.lock().unwrap();
        let members = self.members.lock().unwrap();
        rooms
            .get(room)
            .map(|set| {
                set.iter()
                    .filter_map(|c| {
                        members.get(c).map(|m| MemberView {
                            conn: c.clone(),
                            peer: m.peer_id.clone(),
                            name: m.name.clone(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Snapshot of all rooms for the admin view.
    pub fn snapshot(&self) -> Vec<RoomView> {
        let rooms = self.rooms.lock().unwrap();
        let mut out: Vec<RoomView> = rooms
            .keys()
            .map(|room| RoomView {
                room: room.clone(),
                members: self.room_members(room),
            })
            .collect();
        out.sort_by(|a, b| a.room.cmp(&b.room));
        out
    }

    pub fn counts(&self) -> (usize, usize) {
        (
            self.rooms.lock().unwrap().len(),
            self.members.lock().unwrap().len(),
        )
    }

    fn send_to(&self, conn: &str, msg: &Value) {
        if let Some(m) = self.members.lock().unwrap().get(conn) {
            let _ = m.tx.send(Message::text(msg.to_string()));
        }
    }

    /// Send `msg` to everyone in `room`; skip `except` when `skip` is true.
    fn broadcast(&self, room: &str, except: &str, msg: &Value, skip: bool) {
        let conns: Vec<String> = self
            .rooms
            .lock()
            .unwrap()
            .get(room)
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default();
        let members = self.members.lock().unwrap();
        for c in conns {
            if skip && c == except {
                continue;
            }
            if let Some(m) = members.get(&c) {
                let _ = m.tx.send(Message::text(msg.to_string()));
            }
        }
    }

    fn conn_of_peer(&self, peer: &str) -> Option<String> {
        self.members
            .lock()
            .unwrap()
            .iter()
            .find(|(_, m)| m.peer_id == peer)
            .map(|(c, _)| c.clone())
    }
}

// ─────────────────────────── WebSocket handler ───────────────────────────

/// `GET /rtc/ws?name=&peer=&room=` — upgrade to the signaling socket.
#[handler]
pub async fn signaling(req: &mut Request, res: &mut Response) -> Result<(), StatusError> {
    let name = req.query::<String>("name").unwrap_or_else(|| "guest".into());
    // A stable peer id (the user's UUID when logged in); generated otherwise.
    let peer = req
        .query::<String>("peer")
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| Uuid::new_v4().simple().to_string());
    let room0 = req.query::<String>("room").filter(|r| !r.is_empty());

    WebSocketUpgrade::new()
        .upgrade(req, res, move |socket| handle_socket(socket, name, peer, room0))
        .await
}

async fn handle_socket(ws: WebSocket, name: String, peer: String, room0: Option<String>) {
    let (mut sink, mut stream) = ws.split();
    let (tx, mut rx) = unbounded_channel::<Message>();
    let conn = Uuid::new_v4().simple().to_string();

    hub().add(&conn, &peer, &name, tx.clone());

    // Pump outbound messages to the socket.
    let forward = tokio::spawn(async move {
        while let Some(m) = rx.recv().await {
            if sink.send(m).await.is_err() {
                break;
            }
        }
    });

    let _ = tx.send(Message::text(
        json!({"type":"welcome","conn":conn,"peer":peer}).to_string(),
    ));

    if let Some(room) = room0 {
        do_join(&conn, &name, &peer, &room);
    }

    while let Some(Ok(msg)) = stream.next().await {
        if msg.is_close() {
            break;
        }
        if let Ok(text) = msg.as_str() {
            handle_message(&conn, &name, &peer, text);
        }
    }

    hub().remove(&conn);
    forward.abort();
}

fn do_join(conn: &str, name: &str, peer: &str, room: &str) {
    hub().join(conn, room);
    // Tell the joiner who's already here.
    hub().send_to(
        conn,
        &json!({"type":"room","room":room,"members":hub().room_members(room)}),
    );
    // Tell everyone else someone arrived.
    hub().broadcast(
        room,
        conn,
        &json!({"type":"peer-joined","conn":conn,"peer":peer,"name":name}),
        true,
    );
}

fn handle_message(conn: &str, name: &str, peer: &str, text: &str) {
    let Ok(v): Result<Value, _> = serde_json::from_str(text) else {
        hub().send_to(conn, &json!({"type":"error","message":"invalid json"}));
        return;
    };
    match v.get("type").and_then(Value::as_str).unwrap_or("") {
        "join" => {
            if let Some(room) = v.get("room").and_then(Value::as_str) {
                let nm = v.get("name").and_then(Value::as_str).unwrap_or(name);
                do_join(conn, nm, peer, room);
            }
        }
        "leave" => {
            let room = current_room(conn);
            if let Some(room) = room {
                hub().depart(conn, &room);
            }
        }
        // Relay an SDP offer/answer or ICE candidate to one peer (by conn or peer id).
        "signal" => {
            let target = v
                .get("to")
                .and_then(Value::as_str)
                .and_then(|t| resolve_conn(t));
            if let Some(target) = target {
                hub().send_to(
                    &target,
                    &json!({"type":"signal","from":conn,"peer":peer,"data":v.get("data").cloned().unwrap_or(Value::Null)}),
                );
            }
        }
        "chat" => {
            if let Some(room) = current_room(conn) {
                let textmsg = v.get("text").and_then(Value::as_str).unwrap_or("");
                hub().broadcast(
                    &room,
                    conn,
                    &json!({"type":"chat","from":conn,"name":name,"text":textmsg}),
                    false,
                );
            }
        }
        "invite" => {
            if let (Some(to), Some(room)) = (
                v.get("to").and_then(Value::as_str),
                v.get("room").and_then(Value::as_str),
            ) {
                if let Some(target) = resolve_conn(to) {
                    hub().send_to(
                        &target,
                        &json!({"type":"invite","from":conn,"name":name,"room":room}),
                    );
                }
            }
        }
        _ => {}
    }
}

fn current_room(conn: &str) -> Option<String> {
    hub().members.lock().unwrap().get(conn).and_then(|m| m.room.clone())
}

/// Resolve a target that may be either a connection id or a stable peer id.
fn resolve_conn(target: &str) -> Option<String> {
    if hub().members.lock().unwrap().contains_key(target) {
        Some(target.to_string())
    } else {
        hub().conn_of_peer(target)
    }
}

// ─────────────────────────── ICE / STUN config ───────────────────────────

/// `GET /rtc/config` — ICE servers for clients. Always includes the in-server
/// STUN (LAN, works offline) and, when reachable, Google's public STUN.
#[handler]
pub async fn ice_config(req: &mut Request, res: &mut Response) {
    // Best-effort host the client should use for the local STUN: the host it
    // connected to (so it matches the LAN address it can reach).
    let host = req
        .header::<String>("host")
        .and_then(|h| h.split(':').next().map(|s| s.to_string()))
        .unwrap_or_else(|| "127.0.0.1".into());

    let mut servers = vec![json!({ "urls": [format!("stun:{host}:3478")] })];
    // Google STUN as a fallback when the device is on the internet.
    servers.push(json!({ "urls": [
        "stun:stun.l.google.com:19302",
        "stun:stun1.l.google.com:19302"
    ]}));

    res.render(Json(json!({ "iceServers": servers })));
}

/// `GET /api/rtc/rooms` — current rooms + members (drives the admin view).
#[handler]
pub async fn rooms_json(res: &mut Response) {
    let (rooms, members) = hub().counts();
    res.render(Json(json!({
        "rooms": hub().snapshot(),
        "room_count": rooms,
        "member_count": members,
    })));
}

// ─────────────────────────── Minimal STUN server ───────────────────────────

/// Spawn a tiny RFC 5389 STUN responder on UDP `0.0.0.0:3478`. It answers
/// Binding Requests with an XOR-MAPPED-ADDRESS so a purely-local LAN (no
/// internet, no Google STUN) still yields server-reflexive ICE candidates.
pub fn spawn_stun_server() {
    tokio::spawn(async move {
        let sock = match tokio::net::UdpSocket::bind("0.0.0.0:3478").await {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("STUN server disabled (bind :3478 failed): {e}");
                return;
            }
        };
        tracing::info!("STUN server listening on udp/3478");
        let mut buf = [0u8; 1500];
        loop {
            let (n, src) = match sock.recv_from(&mut buf).await {
                Ok(v) => v,
                Err(_) => continue,
            };
            if let Some(resp) = stun_binding_response(&buf[..n], &src) {
                let _ = sock.send_to(&resp, src).await;
            }
        }
    });
}

const STUN_MAGIC: u32 = 0x2112_A442;

fn stun_binding_response(req: &[u8], src: &std::net::SocketAddr) -> Option<Vec<u8>> {
    if req.len() < 20 {
        return None;
    }
    let msg_type = u16::from_be_bytes([req[0], req[1]]);
    let cookie = u32::from_be_bytes([req[4], req[5], req[6], req[7]]);
    if msg_type != 0x0001 || cookie != STUN_MAGIC {
        return None; // only Binding Requests with the RFC 5389 magic cookie
    }
    let txid = &req[8..20];

    // XOR-MAPPED-ADDRESS (IPv4 only): family, xport, xip.
    let std::net::SocketAddr::V4(v4) = src else {
        return None;
    };
    let xport = v4.port() ^ ((STUN_MAGIC >> 16) as u16);
    let xip = u32::from(*v4.ip()) ^ STUN_MAGIC;

    let mut attr = Vec::with_capacity(12);
    attr.extend_from_slice(&0x0020u16.to_be_bytes()); // XOR-MAPPED-ADDRESS
    attr.extend_from_slice(&8u16.to_be_bytes()); // length
    attr.push(0x00); // reserved
    attr.push(0x01); // family IPv4
    attr.extend_from_slice(&xport.to_be_bytes());
    attr.extend_from_slice(&xip.to_be_bytes());

    let mut out = Vec::with_capacity(20 + attr.len());
    out.extend_from_slice(&0x0101u16.to_be_bytes()); // Binding Success Response
    out.extend_from_slice(&(attr.len() as u16).to_be_bytes());
    out.extend_from_slice(&STUN_MAGIC.to_be_bytes());
    out.extend_from_slice(txid);
    out.extend_from_slice(&attr);
    Some(out)
}
