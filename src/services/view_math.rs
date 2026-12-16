//! Transformation de la vue 2D : zoom, panoramique et passage écran-scène.
type Point = (f64, f64);

#[derive(Clone, Copy)]
pub(crate) struct View {
    pub(crate) zoom: f64,
    pub(crate) pan: Point,
}
impl Default for View {
    fn default() -> Self {
        Self {
            zoom: 1.,
            pan: (0., 0.),
        }
    }
}
#[derive(Clone, Copy)]
pub(crate) struct Transform {
    pub scale: f64,
    pub origin: Point,
}
impl Transform {
    pub fn scene(self, (x, y): Point) -> Point {
        ((x - self.origin.0) / self.scale, (y - self.origin.1) / self.scale)
    }
}
impl View {
    pub fn transform(self, w: f64, h: f64) -> Transform {
        let scale = (w / 240.).min(h / 160.).max(0.001) * self.zoom;
        Transform {
            scale,
            origin: (w / 2. + self.pan.0 * scale, h / 2. + self.pan.1 * scale),
        }
    }
    pub(crate) fn zoom_at(&mut self, point: Point, factor: f64) {
        let zoom = (self.zoom * factor).clamp(0.1, 16.);
        let adjust = self.zoom / zoom - 1.;
        self.pan.0 += (point.0 + self.pan.0) * adjust;
        self.pan.1 += (point.1 + self.pan.1) * adjust;
        self.zoom = zoom;
    }
}
