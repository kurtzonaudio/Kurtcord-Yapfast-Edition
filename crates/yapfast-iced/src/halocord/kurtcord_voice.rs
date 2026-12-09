//! Kurtcord's own voice userplugins, ported from its web client:
//!
//! - Mute notifier: tells this account when a moderator server-mutes or
//!   server-deafens it in a call, moves it, or disconnects it. The work is in
//!   the core's `halocord/mute_notifier.rs`.
//! - Voice VU meters: a small stereo bar beside everyone's name in a call,
//!   moving with what the call hears of them (green, then orange, then red as
//!   it gets loud). The levels are the core's `halocord/vu.rs`, read by the
//!   window as the bar draws itself.

use std::time::Duration;

use iced::{Element, Rectangle, border};
use yapfast_core::{
    chat::VoicePerson,
    halocord::{mute_notifier, vu},
    voice::Participant,
};

use super::{Kind, Plugin, Setting, id};
use crate::{app::Message, ctx::Ctx, widgets};

/// How often a bar is drawn again while it shows, as the guards' meters.
const METER_EVERY: Duration = Duration::from_millis(50);
/// A bar's height and how wide its two sides together are.
const BAR_HEIGHT: f32 = 18.0;
const BAR_WIDTH: f32 = 8.0;
/// The space between its two sides.
const BAR_GAP: f32 = 2.0;

pub(super) const MUTE_NOTIFIER: Plugin = Plugin {
    id: id::MUTE_NOTIFIER,
    name: "Mute notifier",
    about: "Tells you the moment a moderator server-mutes or server-deafens you in a call, drags you to another voice channel, or disconnects you, with a notice naming the channel.",
    on_at_first: false,
    settings: &[NOTICE_MUTE, NOTICE_DEAFEN, NOTICE_MOVED, NOTICE_DISCONNECT],
    apply: apply_mute_notifier,
    hooks: Some(&mute_notifier::MuteNotifier),
};

const NOTICE_MUTE: Setting = Setting {
    key: "mute",
    heading: "When I'm server-muted",
    note: "Shows a notice when a moderator mutes you in a call.",
    kind: Kind::Switch {
        unless_changed: true,
    },
};

const NOTICE_DEAFEN: Setting = Setting {
    key: "deafen",
    heading: "When I'm server-deafened",
    note: "Shows a notice when a moderator deafens you in a call.",
    kind: Kind::Switch {
        unless_changed: true,
    },
};

const NOTICE_MOVED: Setting = Setting {
    key: "moved",
    heading: "When I'm moved",
    note: "Shows a notice when a moderator drags you to another voice channel.",
    kind: Kind::Switch {
        unless_changed: true,
    },
};

const NOTICE_DISCONNECT: Setting = Setting {
    key: "disconnect",
    heading: "When I'm disconnected",
    note: "Shows a notice when a moderator throws you out of voice.",
    kind: Kind::Switch {
        unless_changed: true,
    },
};

fn apply_mute_notifier(kept: &super::Kept, plugin: &Plugin) {
    let at = |key: &str| {
        plugin
            .settings
            .iter()
            .find(|setting| setting.key == key)
            .expect("a Mute notifier setting")
    };
    mute_notifier::set(kept.on(plugin).then(|| mute_notifier::Telling {
        mute: kept.flag(plugin, at("mute")),
        deafen: kept.flag(plugin, at("deafen")),
        moved: kept.flag(plugin, at("moved")),
        disconnect: kept.flag(plugin, at("disconnect")),
    }));
}

pub(super) const VOICE_METERS: Plugin = Plugin {
    id: id::VOICE_METERS,
    name: "Voice VU meters",
    about: "Puts a small stereo level bar beside everyone's name in a call, and in each person's tile in the call itself, moving with their voice as the call hears it: green, then orange, then red as it gets loud. Your own tile reads your microphone.",
    on_at_first: true,
    settings: &[Setting {
        key: "floor",
        heading: "BOTTOM OF THE METER",
        note: "The quietest voice a bar shows. A higher floor makes quiet talkers move the bar more.",
        kind: Kind::Choice {
            names: &["-80 dB", "-70 dB", "-60 dB", "-50 dB", "-40 dB"],
            values: &[80, 70, 60, 50, 40],
            unless_changed: 60,
        },
    }],
    apply: apply_voice_meters,
    hooks: None,
};

fn apply_voice_meters(kept: &super::Kept, plugin: &Plugin) {
    let floor = kept.value(plugin, &plugin.settings[0]) as f32;
    vu::set(kept.on(plugin), Some(-floor));
}

/// Hook: the bar beside `person` in a voice list, while Voice VU meters is
/// on and they're in the call this account is in. `in_call` is false for a
/// row of another channel, where nothing is heard to measure.
pub fn voice_meter<'a>(
    cx: Ctx<'a>,
    person: &VoicePerson,
    in_call: bool,
) -> Option<Element<'a, Message>> {
    if !in_call || person.elsewhere || !cx.layout.halocord.is(id::VOICE_METERS) {
        return None;
    }
    let user = person.id.parse::<u64>().ok()?;
    Some(meter(cx, Whose::User(user)))
}

/// Hook: the bar in a call tile's name chip, while Voice VU meters is on.
/// This account's own tile reads the microphone; everyone else's, what the
/// call hears of them.
pub fn tile_meter<'a>(cx: Ctx<'a>, person: &Participant) -> Option<Element<'a, Message>> {
    if !cx.layout.halocord.is(id::VOICE_METERS) {
        return None;
    }
    let whose = if person.local {
        Whose::Me
    } else {
        Whose::User(person.person.parse::<u64>().ok()?)
    };
    Some(meter(cx, whose))
}

/// Whose levels a bar reads.
#[derive(Clone, Copy)]
enum Whose {
    /// This account's own microphone.
    Me,
    /// Someone else in the call.
    User(u64),
}

impl Whose {
    fn levels(self) -> vu::Levels {
        match self {
            Whose::Me => vu::self_levels(),
            Whose::User(user) => vu::levels(user),
        }
    }
}

/// The bar itself, drawn again from `whose` levels while it shows.
fn meter<'a>(cx: Ctx<'a>, whose: Whose) -> Element<'a, Message> {
    let theme = cx.look.theme;
    let inks = Bars {
        quiet: theme.live,
        loud: theme.loud,
        loudest: theme.danger,
        field: theme.field,
    };
    widgets::gauge(METER_EVERY, move |renderer, bounds| {
        draw(renderer, bounds, whose.levels(), inks);
    })
    .width(BAR_WIDTH)
    .height(BAR_HEIGHT)
    .into()
}

/// What a bar is painted with.
#[derive(Clone, Copy)]
struct Bars {
    quiet: iced::Color,
    loud: iced::Color,
    loudest: iced::Color,
    field: iced::Color,
}

impl Bars {
    fn ink(self, level: f32) -> iced::Color {
        if level >= 0.9 {
            self.loudest
        } else if level >= 0.7 {
            self.loud
        } else {
            self.quiet
        }
    }
}

/// Paints the two sides of a bar, each filled from the bottom by its ear's
/// level, over the field's ground.
fn draw(renderer: &mut widgets::Renderer, bounds: Rectangle, levels: vu::Levels, inks: Bars) {
    use iced::advanced::{Renderer as _, renderer::Quad};
    let side = (bounds.width - BAR_GAP) / 2.0;
    let sides = [
        Rectangle {
            width: side,
            ..bounds
        },
        Rectangle {
            x: bounds.x + side + BAR_GAP,
            width: side,
            ..bounds
        },
    ];
    for (area, level) in sides.into_iter().zip([levels.left, levels.right]) {
        renderer.fill_quad(
            Quad {
                bounds: area,
                border: border::rounded(2.0),
                ..Default::default()
            },
            inks.field,
        );
        if level > 0.0 {
            let height = area.height * level.clamp(0.0, 1.0);
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle {
                        y: area.y + area.height - height,
                        height,
                        ..area
                    },
                    border: border::rounded(2.0),
                    ..Default::default()
                },
                inks.ink(level),
            );
        }
    }
}
