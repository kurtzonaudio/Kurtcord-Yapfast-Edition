//! HaloCord's Kurtcord voice plugins: Mute notifier and Voice VU meters.

use yapfast_core::halocord::{mute_notifier, vu};

use super::{plugin_alone, preview};
use crate::halocord::{Change, MUTE_NOTIFIER, PLUGINS, VOICE_METERS, changed, place};

/// Mute notifier starts off; switched on it tells the core to watch this
/// account's own voice state, and off it stops.
#[test]
fn mute_notifier_switches_the_cores_notices_and_carries_its_switches() {
    let (mut app, _folder) = preview();
    let _alone = plugin_alone();
    let plugin = place(MUTE_NOTIFIER).expect("the plugin");
    assert!(!app.layout.halocord.is(MUTE_NOTIFIER), "off at first");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on: true },
    );
    assert!(mute_notifier::on());
    let moved = PLUGINS[plugin]
        .settings
        .iter()
        .position(|setting| setting.key == "moved")
        .expect("the moved switch");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Flag {
            plugin,
            setting: moved,
            on: false,
        },
    );
    assert!(mute_notifier::on(), "one notice off leaves the rest");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on: false },
    );
    assert!(!mute_notifier::on());
}

/// Voice VU meters starts on; switched off the call stops keeping everyone's
/// levels, a choice moves the floor, and on it keeps them again.
#[test]
fn voice_vu_meters_switch_the_cores_levels_and_carry_their_floor() {
    let (mut app, _folder) = preview();
    let _alone = plugin_alone();
    let plugin = place(VOICE_METERS).expect("the plugin");
    assert!(app.layout.halocord.is(VOICE_METERS), "on at first");
    assert!(vu::on());
    assert_eq!(vu::floor(), vu::FLOOR_DB);
    let floor = PLUGINS[plugin]
        .settings
        .iter()
        .position(|setting| setting.key == "floor")
        .expect("the floor choice");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Choose {
            plugin,
            setting: floor,
            choice: 0,
        },
    );
    assert_eq!(vu::floor(), -80.0);
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on: false },
    );
    assert!(!vu::on());
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on: true },
    );
    assert!(vu::on());
    assert_eq!(vu::floor(), -80.0, "the choice stays");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on: false },
    );
}
