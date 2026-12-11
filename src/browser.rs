//! Server browser: a list of servers with their map, mode, players, bots
//! and ping; pick one to join.
//!
//! The list combines the servers this player joined before (saved), the
//! server built into this copy of the game, the address on the main menu,
//! and a public list kept in the repository (`servers.txt`, downloaded with
//! the system's curl, like the update check). Each server is asked over the
//! game port with a small `Query` (no join), so a server needs nothing but
//! its game port open. A refresh runs on its own thread; the screen shows
//! results as they arrive.
use fiveplay_net::{self as proto, ClientMsg, ServerInfo, ServerMsg};
use std::{
    net::{ToSocketAddrs, UdpSocket},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// The public list (one `host[:port]` per line, `#` comments).
const PUBLIC_LIST: &str =
    "https://raw.githubusercontent.com/draftiermovie/fiveplay/master/servers.txt";
/// Longest wait for answers, and how often an open browser refreshes.
const ANSWER_TIME: Duration = Duration::from_millis(1500);
pub const REFRESH_EVERY: f32 = 10.;
/// Rows shown.
pub const MAX_SERVERS: usize = 10;

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Asking,
    NoAnswer,
    /// It answered in another protocol version (this one).
    Outdated(u8),
    Up {
        info: ServerInfo,
        ping_ms: u32,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub address: String,
    pub status: Status,
}

#[derive(bevy::prelude::Resource, Default)]
pub struct Browser {
    shared: Arc<Mutex<(u32, Vec<Entry>)>>,
    /// Results version last shown, and seconds since the last refresh.
    shown: u32,
    pub since_refresh: f32,
    /// The public list, once downloaded.
    public: Arc<Mutex<Option<Vec<String>>>>,
}
impl Browser {
    pub fn entries(&self) -> Vec<Entry> {
        self.shared.lock().map(|s| s.1.clone()).unwrap_or_default()
    }
    /// True once when new results have arrived since the last call.
    pub fn changed(&mut self) -> bool {
        let version = self.shared.lock().map(|s| s.0).unwrap_or(0);
        let changed = version != self.shown;
        self.shown = version;
        changed
    }
    /// Asks every known server again.
    pub fn refresh(&mut self, mut addresses: Vec<String>) {
        self.since_refresh = 0.;
        let shared = self.shared.clone();
        let public = self.public.clone();
        let started = std::thread::Builder::new()
            .name("fiveplay-browser".into())
            .spawn(move || {
                let listed = {
                    let known = public.lock().ok().and_then(|p| p.clone());
                    known.unwrap_or_else(|| {
                        let url = std::env::var("FIVEPLAY_SERVER_LIST")
                            .unwrap_or_else(|_| PUBLIC_LIST.into());
                        let list = crate::update::fetch(&url)
                            .map(|text| parse_list(&text))
                            .unwrap_or_default();
                        if let Ok(mut p) = public.lock() {
                            *p = Some(list.clone());
                        }
                        list
                    })
                };
                addresses.extend(listed);
                let addresses = unique(addresses);
                publish(
                    &shared,
                    addresses
                        .iter()
                        .map(|a| Entry {
                            address: a.clone(),
                            status: Status::Asking,
                        })
                        .collect(),
                );
                let results = ask(&addresses, |partial| publish(&shared, partial));
                publish(&shared, results);
            });
        if let Err(err) = started {
            bevy::log::warn!("Server browser: cannot start a thread: {err}");
        }
    }
}
fn publish(shared: &Mutex<(u32, Vec<Entry>)>, entries: Vec<Entry>) {
    if let Ok(mut s) = shared.lock() {
        s.0 = s.0.wrapping_add(1);
        s.1 = entries;
    }
}

/// Server addresses from the public list: one per line, `#` starts a
/// comment, blank lines ignored.
pub fn parse_list(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .map(crate::net::Net::clean_pasted_address)
        .filter(|l| !l.is_empty())
        .collect()
}
/// The same server once (by its address with the default port added),
/// first mention first, at most `MAX_SERVERS`.
pub fn unique(addresses: Vec<String>) -> Vec<String> {
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for a in addresses {
        let key = crate::net::Net::endpoint(&a).to_lowercase();
        if key.is_empty() || seen.contains(&key) {
            continue;
        }
        seen.push(key);
        out.push(a.trim().to_string());
        if out.len() == MAX_SERVERS {
            break;
        }
    }
    out
}

/// Queries every address once and collects the answers for up to
/// `ANSWER_TIME`; `progress` gets the list as answers arrive.
fn ask(addresses: &[String], progress: impl Fn(Vec<Entry>)) -> Vec<Entry> {
    let mut entries: Vec<Entry> = addresses
        .iter()
        .map(|a| Entry {
            address: a.clone(),
            status: Status::NoAnswer,
        })
        .collect();
    let Ok(socket) = UdpSocket::bind(("0.0.0.0", 0)) else {
        return entries;
    };
    let _ = socket.set_read_timeout(Some(Duration::from_millis(50)));
    let started = Instant::now();
    let mut sent = Vec::new();
    for (i, address) in addresses.iter().enumerate() {
        let endpoint = crate::net::Net::endpoint(address);
        // Address lookups block, but this is the browser's own thread.
        let Some(target) = endpoint
            .to_socket_addrs()
            .ok()
            .and_then(|mut a| a.find(|a| a.is_ipv4()))
        else {
            continue;
        };
        let query = ClientMsg::Query { nonce: i as u32 }.encode();
        if socket.send_to(&query, target).is_ok() {
            sent.push((i, target, Instant::now()));
        }
    }
    let mut buf = [0u8; 512];
    while started.elapsed() < ANSWER_TIME && entries.iter().any(|e| e.status == Status::NoAnswer) {
        let Ok((n, from)) = socket.recv_from(&mut buf) else {
            continue;
        };
        let bytes = &buf[..n];
        let answered = match ServerMsg::decode(bytes) {
            Some(ServerMsg::Info(info)) => sent
                .iter()
                .find(|(i, addr, _)| *i == info.nonce as usize && *addr == from)
                .map(|&(i, _, at)| {
                    let ping_ms = at.elapsed().as_millis() as u32;
                    (i, Status::Up { info, ping_ms })
                }),
            _ if proto::version_mismatch(bytes) => sent
                .iter()
                .find(|(_, addr, _)| *addr == from)
                .map(|&(i, _, _)| (i, Status::Outdated(bytes[2]))),
            _ => None,
        };
        if let Some((i, status)) = answered {
            entries[i].status = status;
            progress(entries.clone());
        }
    }
    entries
}

/// One row of the browser as table cells: server, map, mode, players
/// (with bots) and ping.
pub fn columns(entry: &Entry) -> [String; 5] {
    let address = entry.address.to_uppercase();
    let note = |text: &str| {
        [
            address.clone(),
            text.to_string(),
            String::new(),
            String::new(),
            String::new(),
        ]
    };
    match &entry.status {
        Status::Asking => note("ASKING..."),
        Status::NoAnswer => note("NO ANSWER"),
        Status::Outdated(v) => note(if *v < proto::VERSION {
            "OLDER SERVER"
        } else {
            "NEWER SERVER"
        }),
        Status::Up { info, ping_ms } => {
            let bots = if info.bots > 0 {
                format!(" +{}", info.bots)
            } else {
                String::new()
            };
            [
                info.name.clone(),
                crate::net::map_of(info.map).name().to_string(),
                crate::net::mode_of(info.mode).name().to_string(),
                format!("{}{bots} / {}", info.players, info.max_players),
                format!("{ping_ms} MS"),
            ]
        }
    }
}
/// Can this row be joined?
pub fn joinable(entry: &Entry) -> bool {
    matches!(&entry.status, Status::Up { info, .. } if info.players < info.max_players)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_public_list_is_read_and_duplicates_dropped() {
        let list = parse_list(
            "# FivePlay servers\n\nplay.example.com\n  10.0.0.5:7000  # home\nudp://play.example.com:7777/\n",
        );
        assert_eq!(
            list,
            ["play.example.com", "10.0.0.5:7000", "play.example.com:7777"]
        );
        // play.example.com and play.example.com:7777 are the same server.
        assert_eq!(unique(list), ["play.example.com", "10.0.0.5:7000"]);
    }
    #[test]
    fn servers_answer_queries_with_their_info() {
        // A stand-in server on this machine answers one query.
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let responder = std::thread::spawn(move || {
            let mut buf = [0u8; 512];
            let (n, from) = server.recv_from(&mut buf).unwrap();
            let Some(ClientMsg::Query { nonce }) = ClientMsg::decode(&buf[..n]) else {
                panic!("expected a query");
            };
            let info = ServerInfo {
                nonce,
                name: "TEST ARENA".into(),
                map: proto::MAP_TIMBERLINE,
                mode: proto::MODE_CTF,
                players: 2,
                bots: 2,
                max_players: 6,
                ..Default::default()
            };
            server
                .send_to(&ServerMsg::Info(info).encode(), from)
                .unwrap();
        });
        let entries = ask(&[format!("127.0.0.1:{port}"), "127.0.0.1:9".into()], |_| {});
        responder.join().unwrap();
        let Status::Up { info, .. } = &entries[0].status else {
            panic!("{entries:?}");
        };
        assert_eq!(info.name, "TEST ARENA");
        assert_eq!(entries[1].status, Status::NoAnswer);
        let row = columns(&entries[0]);
        assert_eq!(row[1], "TIMBERLINE");
        assert_eq!(row[2], "CAPTURE THE FLAG");
        assert_eq!(row[3], "2 +2 / 6");
        assert!(joinable(&entries[0]) && !joinable(&entries[1]));
    }
}
