#[derive(Clone, Copy, Debug)]
pub(super) struct CardLayout {
    pub width: f64,
    pub height: f64,
    pub gutter: f64,
    pub spacing: f64,
}

impl CardLayout {
    pub fn new(width: f64, height: f64) -> Self {
        let width = if width.is_finite() {
            width.max(1.0)
        } else {
            400.0
        };
        let height = if height.is_finite() {
            height.max(1.0)
        } else {
            800.0
        };
        let available = (height - 80.0).max(1.0);
        // A 480×800 original capture has a 259×432 thumbnail. Keep the
        // complete phone's aspect ratio rather than independently crop axes.
        let scale = 0.54_f64.min(((available - 114.0).max(1.0)) / height);
        let card_width = width * scale;
        Self {
            width: card_width,
            height: height * scale,
            gutter: (width - card_width) / 2.0,
            spacing: 14.0_f64.min((width - card_width) / 2.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cards_keep_phone_aspect_and_centering_gutters_on_compact_screens() {
        for (w, h) in [
            (480.0, 800.0),
            (320.0, 568.0),
            (400.0, 400.0),
            (280.0, 300.0),
        ] {
            let layout = CardLayout::new(w, h);
            assert!((layout.width / layout.height - w / h).abs() < 0.0001);
            assert!((layout.width + layout.gutter * 2.0 - w).abs() < 0.0001);
            assert!(layout.height + 114.0 <= h - 80.0);
        }
    }
}
