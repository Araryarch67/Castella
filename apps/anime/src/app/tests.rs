//! Layout regression tests.

use super::*;

/// The player page must not lay out wider than the window, on a phone or in the desktop theater.
#[test]
fn player_page_fits_width() {
    for w in [368.0, 1280.0] {
        player_fits(w);
    }
}

fn player_fits(w: f32) {
    let ctx = egui::Context::default();
    M3Theme::with_variant(0x8C4A60, Variant::Monochrome).pure_black().apply(&ctx);
    let eps = vec![api::Episode { eps: Some(1.0), date: Some("4 Juli,2026".into()), episode_id: "e1".into() }];
    let mut p = player::Player::open(
        &ctx,
        "Uchi no Otouto-domo ga Sumimasen".into(),
        String::new(),
        "Bagi sebagian orang, memiliki adik tentu menjadi sebuah hal yang luar biasa. Namun, apa jadinya jika secara tiba-tiba seseorang memiliki 4 adik sekaligus.".into(),
        eps,
        "e1".into(),
    );
    let mut widest = 0.0f32;
    for _ in 0..3 {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(w, 800.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let o = page_scroll(ui, "t", |ui| {
                    p.page(ui, None, SIDE);
                    ui.min_rect().width()
                });
                widest = widest.max(o.inner).max(o.content_size.x);
            });
        });
        out.textures_delta.clear();
    }
    assert!(widest <= w + 0.5, "content is {widest} wide in a {w} window");
}
