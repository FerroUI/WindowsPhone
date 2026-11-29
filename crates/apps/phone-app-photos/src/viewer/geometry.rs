use ferroui_base::{Point, Size, Vector};

pub(super) const MIN_ZOOM: f64 = 1.0;
pub(super) const MAX_ZOOM: f64 = 3.0;

pub(super) fn zoom(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(MIN_ZOOM, MAX_ZOOM)
    } else {
        MIN_ZOOM
    }
}

pub(super) fn valid(size: Size) -> bool {
    size.width.is_finite() && size.height.is_finite() && size.width > 0.0 && size.height > 0.0
}

pub(super) fn center(size: Size) -> Point {
    Point::new(size.width * 0.5, size.height * 0.5)
}

/// A point in fitted-image coordinates, independent of the current scale.
pub(super) fn image_point(offset: Vector, anchor: Point, scale: f64) -> Point {
    Point::new((offset.x + anchor.x) / scale, (offset.y + anchor.y) / scale)
}

/// Keep the same image point under the moving finger midpoint. Clamping is the
/// only permitted displacement when the zoomed content reaches its bounds.
pub(super) fn anchored_offset(image: Point, anchor: Point, scale: f64, viewport: Size) -> Vector {
    Vector::new(
        (image.x * scale - anchor.x).clamp(0.0, (viewport.width * (scale - 1.0)).max(0.0)),
        (image.y * scale - anchor.y).clamp(0.0, (viewport.height * (scale - 1.0)).max(0.0)),
    )
}

pub(super) fn resized_offset(offset: Vector, old: Size, new: Size, scale: f64) -> Vector {
    if !valid(old) {
        return Vector::default();
    }
    let old_center = center(old);
    let normalized = Point::new(
        (offset.x + old_center.x) / (old.width * scale),
        (offset.y + old_center.y) / (old.height * scale),
    );
    anchored_offset(
        Point::new(normalized.x * new.width, normalized.y * new.height),
        center(new),
        scale,
        new,
    )
}
