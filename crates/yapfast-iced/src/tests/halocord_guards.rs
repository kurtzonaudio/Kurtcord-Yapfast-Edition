//! The guards' settings dialogs: the live levels of everyone else in the
//! call, and each of them their own mute.

use yapfast_core::application::Action;

use super::{change, open_plugin, plugin_alone, preview, shows};
use crate::halocord::{Change, changed, id, place};

/// The guard with `plugin_id` switched on, the preview in Lounge with Bob
/// beside you, and the plugin's dialog open: a row to show and the states
/// that come before frames arrive.
fn watching(app: &mut crate::app::App, plugin_id: &str) {
    let plugin = place(plugin_id).expect("the plugin");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on: true },
    );
    app.layout.halocord.apply();
    let room = "lounge".to_owned();
    app.client.dispatch(Action::SelectRoom(room));
    let _ = app.sync();
    assert!(app.client.state().voice.active(), "the preview joins");
    change(app, |state| {
        let mut bob = state.voice.participants[0].clone();
        bob.id = "preview-bob".into();
        bob.person = "424242".into();
        bob.user = "Bob".into();
        bob.local = false;
        state.voice.participants.push(bob);
    });
    open_plugin(app, plugin_id);
}

#[test]
fn the_stereo_guards_dialog_shows_everyone_elses_levels() {
    // After the window opens, which unplugs what's off by default.
    let (mut app, _folder) = preview();
    let _alone = plugin_alone();
    watching(&mut app, id::STEREO_GUARD);
    assert!(shows(&app, "LIVE LEVELS"));
    assert!(shows(&app, "Bob"), "everyone else has a row");
    assert!(shows(&app, "Mute"), "and their own mute");
    assert!(shows(&app, "Silent"), "nothing heard yet");
}

#[test]
fn the_mic_guards_dialog_shows_everyone_elses_levels() {
    let (mut app, _folder) = preview();
    let _alone = plugin_alone();
    watching(&mut app, id::MIC_SPAM_GUARD);
    assert!(shows(&app, "LIVE LEVELS"));
    assert!(shows(&app, "Bob"));
    assert!(shows(&app, "Mute"));
    assert!(shows(&app, "Silent"));
}
