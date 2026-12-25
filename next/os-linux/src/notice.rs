//! Messages on the screen, by the notification service of the desktop: see
//! <https://specifications.freedesktop.org/notification-spec/latest/>.

use std::io::Result;

use keyrx_host::notice::{Show, Text};

use crate::dbus::{Argument, Bus, Call, Value};

const DESKTOP: &str = "org.freedesktop.Notifications";

/// Shows messages to this user.
pub fn show() -> Show {
    let given = std::env::var("DBUS_SESSION_BUS_ADDRESS").ok();
    let address = given.filter(|a| !a.is_empty()).unwrap_or_else(|| {
        // A service of the system runs as the user but knows nothing of the
        // session.
        format!("unix:path=/run/user/{}/bus", nix::unistd::geteuid())
    });
    show_at(address)
}

/// The same on any bus.
#[must_use]
pub fn show_at(address: String) -> Show {
    let mut screen = Screen {
        address,
        bus: None,
        shown: 0,
    };
    Box::new(move |text| {
        // The desktop may have been started again since the last message.
        let tries = if screen.bus.is_some() { 2 } else { 1 };
        (0..tries).any(|_| screen.show(text).is_ok())
    })
}

struct Screen {
    address: String,
    bus: Option<Bus>,
    /// The number of the message on the screen; 0: none.
    shown: u32,
}

impl Screen {
    fn show(&mut self, text: Option<&Text>) -> Result<()> {
        let mut bus = match self.bus.take() {
            Some(bus) => bus,
            None if text.is_none() && self.shown == 0 => return Ok(()),
            None => Bus::open(&self.address)?,
        };
        // Another desktop may be there now. Its signals (a click, say) do not
        // matter.
        bus.meet(DESKTOP)?;
        let call = |member| Call {
            to: DESKTOP,
            path: "/org/freedesktop/Notifications",
            interface: DESKTOP,
            member,
        };
        if let Some(Text {
            title,
            body,
            seconds,
        }) = text
        {
            let arguments = [
                Argument::Text("keyrx"),
                Argument::Number(self.shown),
                Argument::Text("input-keyboard"),
                Argument::Text(title),
                Argument::Text(body),
                Argument::NoTexts,
                // Critical: also shown when messages are switched off.
                Argument::Hint(Some(("urgency", 2))),
                // Should this process be killed, it goes by itself.
                Argument::Signed(i32::try_from(*seconds * 1000).unwrap_or(0)),
            ];
            let answer = bus.call(call("Notify"), &arguments)?;
            let Some(Value::Number(number)) = answer.first() else {
                return Err(std::io::ErrorKind::InvalidData.into());
            };
            self.shown = u32::try_from(*number).unwrap_or_default();
        } else if self.shown != 0 {
            bus.call(call("CloseNotification"), &[Argument::Number(self.shown)])?;
            self.shown = 0;
        }
        self.bus = Some(bus);
        Ok(())
    }
}
