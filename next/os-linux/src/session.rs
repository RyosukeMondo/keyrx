//! Whether the user is in front of the computer, as logind knows it.
//!
//! The recorder must stop when the screen is locked, and also when another
//! user sits there: keyrx would go on reading what they type.
//!
//! A desktop says that it is locked by `LockedHint`. GNOME and KDE do; a small
//! screen locker that tells nobody is not noticed, unless it is started by
//! `loginctl lock-session`, whose signal is heard here, too.

use std::io::Result;
use std::time::Duration;

use keyrx_host::session::{Presence, TellPresence};

use crate::dbus::{Bus, Call, Message, Value};

const ADDRESS: &str = "unix:path=/run/dbus/system_bus_socket";
const LOGIND: &str = "org.freedesktop.login1";
const RULES: [&str; 2] = [
    "type='signal',sender='org.freedesktop.login1'",
    "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',\
     arg0='org.freedesktop.login1'",
];

/// How long until a computer without an answer is asked again.
const REST: Duration = Duration::from_secs(5);

/// Watches the session of this user and returns at once.
pub fn watch(tell: TellPresence) {
    let given = std::env::var("DBUS_SYSTEM_BUS_ADDRESS").ok();
    let address = given.unwrap_or_else(|| ADDRESS.into());
    watch_at(address, nix::unistd::geteuid().as_raw(), tell);
}

/// The same for any user and any bus.
pub fn watch_at(address: String, uid: u32, tell: TellPresence) {
    // Without a thread nothing is ever told, and so nothing is recorded.
    let _ = std::thread::Builder::new().spawn(move || {
        let told = None;
        let mut watcher = Watcher { uid, tell, told };
        // It only comes back when something is wrong.
        while watcher.watch(&address).is_err() && watcher.say(Presence::Unknown) {
            std::thread::sleep(REST);
        }
    });
}

struct Watcher {
    uid: u32,
    tell: TellPresence,
    told: Option<Presence>,
}

impl Watcher {
    fn watch(&mut self, address: &str) -> Result<()> {
        let mut bus = Bus::open(address)?;
        for rule in RULES {
            bus.listen(rule)?;
        }
        while self.say(asked(&mut bus, self.uid)?) {
            let signal = bus.signal()?;
            // Told at once: when the hint comes, the password is being typed.
            if locks(&signal) && !self.say(Presence::Away) {
                break;
            }
        }
        Ok(())
    }

    /// `false` if nobody listens any more.
    fn say(&mut self, now: Presence) -> bool {
        if self.told == Some(now) {
            return true;
        }
        self.told = Some(now);
        (self.tell)(now)
    }
}

/// The screen will be locked, or the computer sleeps.
fn locks(signal: &Message) -> bool {
    match signal.member.as_str() {
        "Lock" => true,
        "PrepareForSleep" => signal.body.first() == Some(&Value::Bool(true)),
        _ => false,
    }
}

fn asked(bus: &mut Bus, uid: u32) -> Result<Presence> {
    let call = Call {
        to: LOGIND,
        path: "/org/freedesktop/login1",
        interface: "org.freedesktop.login1.Manager",
        member: "ListSessions",
    };
    let sessions = bus.call(call, &[])?;
    for session in sessions.first().map(Value::many).unwrap_or_default() {
        // Its number, the user, the name of the user, the seat, the path.
        let [_, Value::Number(user), .., Value::Text(path)] = session.many() else {
            continue;
        };
        if *user != u64::from(uid) {
            continue;
        }
        let call = Call {
            path,
            interface: "org.freedesktop.DBus.Properties",
            member: "GetAll",
            ..call
        };
        // It may have ended meanwhile.
        let session = bus.call(call, &["org.freedesktop.login1.Session"]);
        if session.is_ok_and(|s| s.first().is_some_and(is_present)) {
            return Ok(Presence::Present);
        }
    }
    Ok(Presence::Away)
}

/// In front of its seat, not from far away, not a login screen, not locked.
fn is_present(session: &Value) -> bool {
    let is = |name: &str| session.get(name) == Some(&Value::Bool(true));
    let class = session.get("Class").and_then(Value::text);
    let user = class.is_some_and(|c| c == "user" || c == "user-early");
    user && is("Active") && !is("Remote") && !is("LockedHint")
}
