#![allow(dead_code)]
/// Minimal D-Bus 1.0 little-endian message framing for IBus communication on Linux.
/// Zero external C/Rust dependencies so static `x86_64-unknown-linux-musl` builds cleanly anywhere.

pub const DBUS_TYPE_METHOD_CALL: u8 = 1;
pub const DBUS_TYPE_METHOD_RETURN: u8 = 2;
pub const DBUS_TYPE_SIGNAL: u8 = 4;

pub const HDR_PATH: u8 = 1;
pub const HDR_INTERFACE: u8 = 2;
pub const HDR_MEMBER: u8 = 3;
pub const HDR_REPLY_SERIAL: u8 = 5;
pub const HDR_DESTINATION: u8 = 6;
pub const HDR_SIGNATURE: u8 = 8;

pub struct DbusWriter {
    buf: Vec<u8>,
}

impl DbusWriter {
    pub fn new() -> Self {
        Self { buf: Vec::with_capacity(128) }
    }

    pub fn align(&mut self, boundary: usize) {
        let rem = self.buf.len() % boundary;
        if rem != 0 {
            self.buf.resize(self.buf.len() + (boundary - rem), 0);
        }
    }

    pub fn push_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub fn push_u32(&mut self, v: u32) {
        self.align(4);
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn push_bool(&mut self, v: bool) {
        self.push_u32(if v { 1 } else { 0 });
    }

    pub fn push_string(&mut self, s: &str) {
        self.push_u32(s.len() as u32);
        self.buf.extend_from_slice(s.as_bytes());
        self.buf.push(0);
    }

    pub fn push_signature(&mut self, sig: &str) {
        self.push_u8(sig.len() as u8);
        self.buf.extend_from_slice(sig.as_bytes());
        self.buf.push(0);
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}

pub fn build_dbus_message(
    msg_type: u8,
    serial: u32,
    path: Option<&str>,
    iface: Option<&str>,
    member: Option<&str>,
    dest: Option<&str>,
    reply_serial: Option<u32>,
    body_sig: Option<&str>,
    body: &[u8],
) -> Vec<u8> {
    let mut fields = DbusWriter::new();
    let mut add_str_field = |code: u8, sig: &str, val: &str| {
        fields.align(8);
        fields.push_u8(code);
        fields.push_signature(sig);
        fields.push_string(val);
    };

    if let Some(p) = path {
        add_str_field(HDR_PATH, "o", p);
    }
    if let Some(i) = iface {
        add_str_field(HDR_INTERFACE, "s", i);
    }
    if let Some(m) = member {
        add_str_field(HDR_MEMBER, "s", m);
    }
    if let Some(d) = dest {
        add_str_field(HDR_DESTINATION, "s", d);
    }
    if let Some(rs) = reply_serial {
        fields.align(8);
        fields.push_u8(HDR_REPLY_SERIAL);
        fields.push_signature("u");
        fields.push_u32(rs);
    }
    if let Some(sig) = body_sig {
        if !sig.is_empty() {
            fields.align(8);
            fields.push_u8(HDR_SIGNATURE);
            fields.push_signature("g");
            fields.push_signature(sig);
        }
    }

    let field_bytes = fields.into_bytes();
    let mut msg = DbusWriter::new();
    msg.push_u8(b'l'); // Little-endian
    msg.push_u8(msg_type);
    msg.push_u8(0); // Flags
    msg.push_u8(1); // Protocol version 1
    msg.push_u32(body.len() as u32);
    msg.push_u32(serial);
    msg.push_u32(field_bytes.len() as u32);
    msg.buf.extend_from_slice(&field_bytes);
    msg.align(8);
    msg.buf.extend_from_slice(body);
    msg.into_bytes()
}

/// Parse `~/.config/ibus/bus/*` or `IBUS_ADDRESS` to extract the UNIX socket path.
pub fn parse_ibus_unix_path(address: &str) -> Option<String> {
    for part in address.split(',') {
        if let Some(p) = part.strip_prefix("unix:path=") {
            return Some(p.to_string());
        }
        if let Some(p) = part.strip_prefix("path=") {
            return Some(p.to_string());
        }
        if let Some(p) = part.strip_prefix("unix:abstract=") {
            return Some(format!("\0{}", p));
        }
        if let Some(p) = part.strip_prefix("abstract=") {
            return Some(format!("\0{}", p));
        }
    }
    None
}

/// Generate standard IBus component XML so `ibus-daemon` discovers VietIME automatically.
pub fn component_xml(exec_path: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<component>
    <name>org.freedesktop.IBus.VietIME</name>
    <description>VietIME Game-Safe Vietnamese Input Engine (Telex &amp; VNI)</description>
    <exec>{exec_path} --ibus</exec>
    <version>0.1.0</version>
    <author>Astrix</author>
    <license>MIT</license>
    <homepage>https://github.com/local/vietime</homepage>
    <textdomain>vietime</textdomain>
    <engines>
        <engine>
            <name>vietime</name>
            <language>vi</language>
            <license>MIT</license>
            <author>Astrix</author>
            <layout>us</layout>
            <longname>VietIME (Telex / VNI Game-Safe)</longname>
            <description>Vietnamese Telex &amp; VNI input method with Game Mode protection and NumLock hold toggle</description>
            <rank>99</rank>
            <symbol>VI</symbol>
        </engine>
    </engines>
</component>
"#
    )
}

#[cfg(target_os = "linux")]
pub mod linux_bus {
    use super::*;
    use crate::ibus_session::{IbusAction, IbusSession};
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};
    use vietime_core::Config;

    fn find_ibus_address() -> Option<String> {
        if let Ok(addr) = std::env::var("IBUS_ADDRESS") {
            if !addr.is_empty() {
                return Some(addr);
            }
        }
        let home = std::env::var("HOME").ok()?;
        let bus_dir = PathBuf::from(home).join(".config/ibus/bus");
        let entries = std::fs::read_dir(bus_dir).ok()?;
        for entry in entries.flatten() {
            if let Ok(content) = std::fs::read_to_string(entry.path()) {
                for line in content.lines() {
                    if let Some(addr) = line.strip_prefix("IBUS_ADDRESS=") {
                        return Some(addr.trim().trim_matches('\'').trim_matches('"').to_string());
                    }
                }
            }
        }
        None
    }

    pub fn run_ibus_daemon(cfg: Config) -> std::io::Result<()> {
        let addr = find_ibus_address().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "IBUS_ADDRESS not found. Ensure ibus-daemon is running.",
            )
        })?;
        let sock_path = parse_ibus_unix_path(&addr).ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "Unsupported IBUS_ADDRESS")
        })?;

        let mut stream = UnixStream::connect(&sock_path)?;
        stream.set_read_timeout(Some(Duration::from_millis(40)))?;

        // D-Bus SASL EXTERNAL authentication
        let uid_hex: String = unsafe { libc_getuid() }
            .to_string()
            .as_bytes()
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect();
        stream.write_all(format!("\0AUTH EXTERNAL {}\r\n", uid_hex).as_bytes())?;
        let mut auth_buf = [0u8; 256];
        let n = stream.read(&mut auth_buf)?;
        let resp = String::from_utf8_lossy(&auth_buf[..n]);
        if !resp.starts_with("OK ") {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                format!("D-Bus auth rejected: {}", resp.trim()),
            ));
        }
        stream.write_all(b"BEGIN\r\n")?;

        let mut serial: u32 = 1;
        // 1. Hello
        let hello = build_dbus_message(
            DBUS_TYPE_METHOD_CALL,
            serial,
            Some("/org/freedesktop/DBus"),
            Some("org.freedesktop.DBus"),
            Some("Hello"),
            Some("org.freedesktop.DBus"),
            None,
            None,
            &[],
        );
        serial += 1;
        stream.write_all(&hello)?;

        // 2. RequestName org.freedesktop.IBus.VietIME
        let mut req_body = DbusWriter::new();
        req_body.push_string("org.freedesktop.IBus.VietIME");
        req_body.push_u32(0);
        let req_name = build_dbus_message(
            DBUS_TYPE_METHOD_CALL,
            serial,
            Some("/org/freedesktop/DBus"),
            Some("org.freedesktop.DBus"),
            Some("RequestName"),
            Some("org.freedesktop.DBus"),
            None,
            Some("su"),
            &req_body.into_bytes(),
        );
        serial += 1;
        stream.write_all(&req_name)?;

        let mut session = IbusSession::new(cfg);
        let start = Instant::now();
        let mut header_buf = [0u8; 16];

        loop {
            let now_ms = start.elapsed().as_millis() as u64;
            for act in session.on_timer_tick(now_ms) {
                emit_ibus_action(&mut stream, &mut serial, &act)?;
            }

            match stream.read_exact(&mut header_buf) {
                Ok(()) => {
                    let body_len = u32::from_le_bytes([
                        header_buf[4],
                        header_buf[5],
                        header_buf[6],
                        header_buf[7],
                    ]) as usize;
                    let msg_serial = u32::from_le_bytes([
                        header_buf[8],
                        header_buf[9],
                        header_buf[10],
                        header_buf[11],
                    ]);
                    let fields_len = u32::from_le_bytes([
                        header_buf[12],
                        header_buf[13],
                        header_buf[14],
                        header_buf[15],
                    ]) as usize;
                    let pad = (8 - (fields_len % 8)) % 8;
                    let mut rest = vec![0u8; fields_len + pad + body_len];
                    stream.read_exact(&mut rest)?;

                    let fields_slice = &rest[..fields_len];
                    let body_slice = &rest[fields_len + pad..];
                    let member = extract_member_ascii(fields_slice);

                    match member.as_deref() {
                        Some("CreateEngine") => {
                            let mut b = DbusWriter::new();
                            b.push_string("/org/freedesktop/IBus/Engine/VietIME/1");
                            let reply = build_dbus_message(
                                DBUS_TYPE_METHOD_RETURN,
                                serial,
                                None,
                                None,
                                None,
                                None,
                                Some(msg_serial),
                                Some("o"),
                                &b.into_bytes(),
                            );
                            serial += 1;
                            stream.write_all(&reply)?;
                        }
                        Some("FocusIn") => {
                            for act in session.on_focus_in() {
                                emit_ibus_action(&mut stream, &mut serial, &act)?;
                            }
                            send_empty_return(&mut stream, &mut serial, msg_serial)?;
                        }
                        Some("FocusOut") => {
                            for act in session.on_focus_out() {
                                emit_ibus_action(&mut stream, &mut serial, &act)?;
                            }
                            send_empty_return(&mut stream, &mut serial, msg_serial)?;
                        }
                        Some("Reset") => {
                            for act in session.on_reset() {
                                emit_ibus_action(&mut stream, &mut serial, &act)?;
                            }
                            send_empty_return(&mut stream, &mut serial, msg_serial)?;
                        }
                        Some("ProcessKeyEvent") if body_slice.len() >= 12 => {
                            let keysym = u32::from_le_bytes([
                                body_slice[0], body_slice[1], body_slice[2], body_slice[3],
                            ]);
                            let keycode = u32::from_le_bytes([
                                body_slice[4], body_slice[5], body_slice[6], body_slice[7],
                            ]);
                            let state = u32::from_le_bytes([
                                body_slice[8], body_slice[9], body_slice[10], body_slice[11],
                            ]);
                            let rep = session.process_key_event(keysym, keycode, state, now_ms);
                            for act in &rep.actions {
                                emit_ibus_action(&mut stream, &mut serial, act)?;
                            }
                            let mut b = DbusWriter::new();
                            b.push_bool(rep.handled);
                            let reply = build_dbus_message(
                                DBUS_TYPE_METHOD_RETURN,
                                serial,
                                None,
                                None,
                                None,
                                None,
                                Some(msg_serial),
                                Some("b"),
                                &b.into_bytes(),
                            );
                            serial += 1;
                            stream.write_all(&reply)?;
                        }
                        Some("Destroy") => break,
                        _ => {}
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {
                    continue;
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    fn send_empty_return(stream: &mut UnixStream, serial: &mut u32, reply_to: u32) -> std::io::Result<()> {
        let reply = build_dbus_message(
            DBUS_TYPE_METHOD_RETURN,
            *serial,
            None,
            None,
            None,
            None,
            Some(reply_to),
            None,
            &[],
        );
        *serial += 1;
        stream.write_all(&reply)
    }

    fn emit_ibus_action(stream: &mut UnixStream, serial: &mut u32, act: &IbusAction) -> std::io::Result<()> {
        let engine_path = "/org/freedesktop/IBus/Engine/VietIME/1";
        let engine_iface = "org.freedesktop.IBus.Engine";
        match act {
            IbusAction::CommitText(text) => {
                let body = encode_ibus_text_variant(text);
                let sig = build_dbus_message(
                    DBUS_TYPE_SIGNAL,
                    *serial,
                    Some(engine_path),
                    Some(engine_iface),
                    Some("CommitText"),
                    None,
                    None,
                    Some("v"),
                    &body,
                );
                *serial += 1;
                stream.write_all(&sig)?;
            }
            IbusAction::UpdatePreedit(text) => {
                let mut w = DbusWriter::new();
                w.buf.extend_from_slice(&encode_ibus_text_variant(text));
                w.push_u32(text.chars().count() as u32);
                w.push_bool(true);
                let sig = build_dbus_message(
                    DBUS_TYPE_SIGNAL,
                    *serial,
                    Some(engine_path),
                    Some(engine_iface),
                    Some("UpdatePreeditText"),
                    None,
                    None,
                    Some("vub"),
                    &w.into_bytes(),
                );
                *serial += 1;
                stream.write_all(&sig)?;
            }
            IbusAction::HidePreedit => {
                let sig = build_dbus_message(
                    DBUS_TYPE_SIGNAL,
                    *serial,
                    Some(engine_path),
                    Some(engine_iface),
                    Some("HidePreeditText"),
                    None,
                    None,
                    None,
                    &[],
                );
                *serial += 1;
                stream.write_all(&sig)?;
            }
            IbusAction::StatusLabel(_) => {}
        }
        Ok(())
    }

    /// Encode an IBusText D-Bus variant: `(sa{sv}sv)` -> `("IBusText", {}, text, IBusAttrList)`
    fn encode_ibus_text_variant(text: &str) -> Vec<u8> {
        let mut w = DbusWriter::new();
        w.push_signature("(sa{sv}sv)");
        w.align(8);
        w.push_string("IBusText");
        w.push_u32(0); // empty a{sv} attachments
        w.push_string(text);
        // Empty IBusAttrList variant: `(sa{sv}av)`
        w.push_signature("(sa{sv}av)");
        w.align(8);
        w.push_string("IBusAttrList");
        w.push_u32(0); // empty a{sv}
        w.push_u32(0); // empty av
        w.into_bytes()
    }

    fn extract_member_ascii(fields: &[u8]) -> Option<String> {
        for known in [
            "ProcessKeyEvent",
            "CreateEngine",
            "FocusIn",
            "FocusOut",
            "Reset",
            "Destroy",
        ] {
            if fields.windows(known.len()).any(|w| w == known.as_bytes()) {
                return Some(known.to_string());
            }
        }
        None
    }

    extern "C" {
        #[link_name = "getuid"]
        fn libc_getuid() -> u32;
    }
}
