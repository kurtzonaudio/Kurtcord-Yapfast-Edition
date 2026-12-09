//! HaloCord's Mute notifier, from Kurtcord's web plugin: when a moderator
//! server-mutes or server-deafens this account in a call, drags it to another
//! channel, or throws it out of voice, a notice says so.
//!
//! Discord's own client says nothing of these, and who did it is written only
//! in the server's audit log, which the account may not be allowed to read.
//! So the notices say a moderator did it, and the channel it happened in. The
//! web plugin's cooperative local-mute relay, which DMs other MuteNotifier
//! users, is not here: it needs messages that delete themselves, and the
//! plugin's own local mutes are already this account's business only.

use std::sync::{
    LazyLock, Mutex,
    atomic::{AtomicBool, Ordering},
};

use super::Hooks;
use crate::{
    application::{Action, Application, Effect},
    chat::Alert,
};

/// What the notifier tells of, as the plugin's switches set it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Telling {
    pub mute: bool,
    pub deafen: bool,
    pub moved: bool,
    pub disconnect: bool,
}

static TELLING: Mutex<Telling> = Mutex::new(Telling {
    mute: true,
    deafen: true,
    moved: true,
    disconnect: true,
});
static ON: AtomicBool = AtomicBool::new(true);

/// Sets what the notifier tells of; `None` turns it off.
pub fn set(telling: Option<Telling>) {
    ON.store(telling.is_some(), Ordering::Relaxed);
    if let Some(telling) = telling {
        *TELLING.lock().unwrap() = telling;
    }
}

/// Whether the notifier is on.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// What this account's own call shows, and what it asked for last.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Watch {
    room: Option<String>,
    server_muted: bool,
    server_deafened: bool,
    /// The room this account asked to join since the last look.
    asked: Option<String>,
    /// This account asked to leave since the last look.
    leaving: bool,
    /// Whether a call was seen once, so the first look tells of nothing.
    seen: bool,
}

impl Watch {
    /// Looks at `room`, `server_muted` and `server_deafened`, and says what
    /// just happened to this account, if anything.
    fn look(
        &mut self,
        room: Option<&str>,
        server_muted: bool,
        server_deafened: bool,
        telling: Telling,
    ) -> Option<Happened> {
        let happened = if !self.seen {
            None
        } else if self.room.as_deref() == room {
            if server_muted && !self.server_muted && telling.mute {
                room.map(|_| Happened::Muted)
            } else if server_deafened && !self.server_deafened && telling.deafen {
                room.map(|_| Happened::Deafened)
            } else {
                None
            }
        } else if let Some(was) = self.room.clone() {
            match room {
                None if self.leaving => None,
                None if telling.disconnect => Some(Happened::Disconnected(was)),
                Some(to) if self.asked.as_deref() == Some(to) => None,
                Some(to) if telling.moved => Some(Happened::Moved(to.to_owned())),
                _ => None,
            }
        } else {
            // A call joined: nothing to tell.
            None
        };
        self.room = room.map(str::to_owned);
        self.server_muted = server_muted;
        self.server_deafened = server_deafened;
        self.asked = None;
        self.leaving = false;
        self.seen = true;
        happened
    }
}

/// Something that happened to this account's call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Happened {
    Muted,
    Deafened,
    Moved(String),
    /// Thrown out of the call that was open, by its id.
    Disconnected(String),
}

static WATCH: LazyLock<Mutex<Watch>> = LazyLock::new(Mutex::default);

/// The channel `room` is called, as a notice says it.
fn channel_name(app: &Application, room: &str) -> String {
    app.state
        .rooms
        .iter()
        .find(|listed| listed.id == room)
        .map_or_else(|| "voice".to_owned(), |listed| format!("#{}", listed.name))
}

/// What a notice says.
pub fn words(app: &Application, happened: &Happened) -> (String, String, String) {
    match happened {
        Happened::Muted => (
            "You were muted".into(),
            format!(
                "A moderator muted you in {}.",
                channel_name(app, app.state.voice.room.as_deref().unwrap_or_default())
            ),
            app.state.voice.room.clone().unwrap_or_default(),
        ),
        Happened::Deafened => (
            "You were deafened".into(),
            format!(
                "A moderator deafened you in {}.",
                channel_name(app, app.state.voice.room.as_deref().unwrap_or_default())
            ),
            app.state.voice.room.clone().unwrap_or_default(),
        ),
        Happened::Moved(to) => (
            "You were moved".into(),
            format!("A moderator moved you to {}.", channel_name(app, to)),
            to.clone(),
        ),
        Happened::Disconnected(from) => (
            "You were disconnected".into(),
            format!(
                "A moderator disconnected you from {}.",
                channel_name(app, from)
            ),
            from.clone(),
        ),
    }
}

pub struct MuteNotifier;

impl Hooks for MuteNotifier {
    fn id(&self) -> &'static str {
        "mute-notifier"
    }

    fn action(&self, action: &Action) -> bool {
        if !on() {
            return true;
        }
        let mut watch = WATCH.lock().unwrap();
        match action {
            Action::Voice(crate::voice::Command::Join(room)) | Action::RequestJoinVoice(room) => {
                watch.asked = Some(room.clone());
                watch.leaving = false;
            }
            Action::Voice(crate::voice::Command::Leave) => {
                watch.leaving = true;
                watch.asked = None;
            }
            _ => {}
        }
        true
    }

    fn after(&self, app: &Application, effects: &mut Vec<Effect>) {
        if !on() {
            return;
        }
        let voice = &app.state.voice;
        let me = voice.participants.iter().find(|person| person.local);
        let server_muted = me.is_some_and(|person| person.server_muted);
        let server_deafened = me.is_some_and(|person| person.server_deafened);
        let telling = *TELLING.lock().unwrap();
        let happened = WATCH.lock().unwrap().look(
            voice.room.as_deref(),
            server_muted,
            server_deafened,
            telling,
        );
        let Some(happened) = happened else {
            return;
        };
        let (title, body, room) = words(app, &happened);
        if room.is_empty() {
            return;
        }
        effects.push(Effect::Notify(Alert {
            room,
            title,
            body,
            picture: None,
            call: false,
            mention: false,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Telling = Telling {
        mute: true,
        deafen: true,
        moved: true,
        disconnect: true,
    };

    #[test]
    fn a_server_mute_or_deafen_is_told_once_each() {
        let mut watch = Watch::default();
        assert_eq!(watch.look(Some("1"), false, false, ALL), None, "first look");
        assert_eq!(
            watch.look(Some("1"), true, false, ALL),
            Some(Happened::Muted)
        );
        assert_eq!(watch.look(Some("1"), true, false, ALL), None, "still muted");
        assert_eq!(
            watch.look(Some("1"), true, true, ALL),
            Some(Happened::Deafened)
        );
        assert_eq!(
            watch.look(Some("1"), false, false, ALL),
            None,
            "coming back isn't told"
        );
    }

    #[test]
    fn a_switch_off_keeps_its_notice_quiet() {
        let mut watch = Watch::default();
        watch.look(Some("1"), false, false, ALL);
        let quiet = Telling { mute: false, ..ALL };
        assert_eq!(watch.look(Some("1"), true, false, quiet), None);
        // The mute came while this notice was off: nothing to replay now
        // that it's back on.
        assert!(watch.look(Some("1"), true, false, ALL).is_none());
        assert_eq!(watch.look(Some("1"), false, false, ALL), None);
    }

    #[test]
    fn a_move_is_told_unless_this_account_asked_for_the_room() {
        let mut watch = Watch::default();
        watch.look(Some("1"), false, false, ALL);
        assert_eq!(
            watch.look(Some("2"), false, false, ALL),
            Some(Happened::Moved("2".into()))
        );
        watch.asked = Some("3".into());
        assert_eq!(watch.look(Some("3"), false, false, ALL), None);
        assert_eq!(watch.asked, None, "the ask is spent");
    }

    #[test]
    fn leaving_quietly_is_no_disconnect_but_being_thrown_out_is() {
        let mut watch = Watch::default();
        watch.look(Some("1"), false, false, ALL);
        watch.leaving = true;
        assert_eq!(watch.look(None, false, false, ALL), None);
        assert!(!watch.leaving);
        watch.look(Some("1"), false, false, ALL);
        assert_eq!(
            watch.look(None, false, false, ALL),
            Some(Happened::Disconnected("1".into()))
        );
    }

    #[test]
    fn a_call_joined_after_another_is_no_move() {
        let mut watch = Watch::default();
        watch.look(None, false, false, ALL);
        assert_eq!(watch.look(Some("1"), false, false, ALL), None);
    }
}
