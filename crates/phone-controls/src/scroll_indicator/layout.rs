//! Content units may be physical pixels or a virtualized panel's logical
//! units. Only their ratio is used; track geometry always comes from the actual
//! mounted ScrollContentPresenter.
const MIN_THUMB: f64 = 18.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Thumb {
    pub offset: f64,
    pub length: f64,
}

pub(super) fn thumb(track: f64, viewport: f64, extent: f64, offset: f64) -> Option<Thumb> {
    if ![track, viewport, extent, offset]
        .into_iter()
        .all(f64::is_finite)
        || track <= 0.0
        || viewport <= 0.0
        || extent - viewport <= 0.001
    {
        return None;
    }
    let length = (track * viewport / extent).clamp(MIN_THUMB.min(track), track);
    let offset = (offset / (extent - viewport)).clamp(0.0, 1.0) * (track - length);
    Some(Thumb { offset, length })
}
