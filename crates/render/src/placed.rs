//! Laid-out text and click areas of a slide, in slide coordinates, without drawing — for exports
//! that put real text over a raster (PDF text layer, links) and for text extraction.

use deckcraft_model::resolve::{self, Ctx};
use deckcraft_model::text::{Hyperlink, RunKind, TextBody};
use deckcraft_model::{Presentation, Shape, ShapeId, ShapeKind};
use deckcraft_text::{Fields, Opts, TextLayout};
use kurbo::{Affine, Rect};

use crate::{SlideFields, shape_geometry, table};

/// One shape's text as drawn on the slide.
pub struct PlacedText {
    pub layout: TextLayout,
    /// Text-local → slide points (text rotation included, flips not: see [`crate::text_transform`]).
    /// Text-local space is the shape's own space, except inside a group whose child coordinates
    /// scale the shape: there the text is set at the shape's size on the slide, as the renderer
    /// draws it, so font sizes and insets stay in points.
    pub transform: Affine,
    pub body: TextBody,
    /// The shape the text belongs to (a table for its cell text).
    pub shape: ShapeId,
    /// Whether the text sits in the slide's own shapes, not the layout's or master's graphics.
    pub own: bool,
    /// Whether the text can be drawn as vector glyphs over the raster in place of the renderer's
    /// own drawing and look the same: plain filled glyphs in a plain shape, see [`vector_texts`].
    pub vector: bool,
}

/// A clickable area: a shape action or a text hyperlink.
pub struct PlacedLink {
    /// Slide-space bounding box.
    pub rect: Rect,
    pub link: Hyperlink,
    /// The shape that owns the link (for a text hyperlink, the shape holding the text).
    pub shape: ShapeId,
    /// A hyperlink on text, not the shape's own action.
    pub text: bool,
}

/// A shape of the slide itself (not of its layout or master) with its slide-space bounding box:
/// what a click in a slide show lands on.
pub struct PlacedShape {
    pub id: ShapeId,
    /// Index into [`Placed::shapes`] of the group this shape is in.
    pub parent: Option<usize>,
    pub is_group: bool,
    /// Slide-space bounding box.
    pub rect: Rect,
    /// The shape's own action (Insert ▸ Action), not its text hyperlinks.
    pub link: Option<Hyperlink>,
    /// The shape's outline and fill as plain paths in slide points, when a PDF export can draw them
    /// as vector art instead of raster: see [`vector_shapes`].
    pub vector: Option<Vec<VectorPath>>,
    /// The shape's picture, when a PDF export can embed it as an image instead of raster: see
    /// [`vector_shapes`].
    pub picture: Option<VectorPicture>,
    /// Slide-space box of everything the shape draws, line and effects included.
    pub ink: Rect,
}

/// A plain picture: stretched (and cropped) in a rectangle, nothing done to its pixels.
#[derive(Clone, Debug)]
pub struct VectorPicture {
    pub media: deckcraft_model::MediaId,
    /// Where the whole image goes, in shape-local points (a crop makes it larger than `clip`).
    pub dest: Rect,
    /// The shape's box, in shape-local points: the picture shows only inside it.
    pub clip: Rect,
    /// Shape-local → slide points.
    pub transform: Affine,
    /// 0–1.
    pub alpha: f64,
}

/// One filled and/or stroked path of a plain shape, in slide points.
#[derive(Clone, Debug)]
pub struct VectorPath {
    pub path: kurbo::BezPath,
    pub fill: Option<deckcraft_color::Rgba>,
    /// A linear or circular gradient instead of the solid `fill`.
    pub gradient: Option<VectorGradient>,
    pub even_odd: bool,
    pub stroke: Option<VectorStroke>,
}

/// Where a [`VectorGradient`] runs, in the shape's own coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VectorGradientKind {
    /// From `from` (offset 0) to `to` (offset 1).
    Linear { from: kurbo::Point, to: kurbo::Point },
    /// A circular gradient: offset 0 at `focus`, offset 1 on the circle of `radius` around `center`.
    Radial { focus: kurbo::Point, center: kurbo::Point, radius: f64 },
}

/// A gradient as the renderer lays it out: in the shape's own coordinates, with `to_slide`
/// taking them to slide points (so the gradient turns and stretches with the shape), and the stops
/// already ramped the way PowerPoint blends them.
#[derive(Clone, Debug)]
pub struct VectorGradient {
    pub kind: VectorGradientKind,
    pub to_slide: Affine,
    /// Offsets 0–1 and colours, in increasing order.
    pub stops: Vec<(f64, deckcraft_color::Rgba)>,
}

#[derive(Clone, Debug)]
pub struct VectorStroke {
    pub color: deckcraft_color::Rgba,
    /// Width in points.
    pub width: f64,
    pub cap: deckcraft_model::style::LineCap,
    pub join: deckcraft_model::style::LineJoin,
}

#[derive(Default)]
pub struct Placed {
    pub texts: Vec<PlacedText>,
    pub links: Vec<PlacedLink>,
    /// The slide's own shapes in drawing order (back to front; a group before its children). Hidden
    /// shapes are left out.
    pub shapes: Vec<PlacedShape>,
}

/// Text and links of slide `index` (master and layout graphics first, as rendered).
pub fn place_slide(pres: &Presentation, index: usize) -> Placed {
    place_slide_with(pres, index, &crate::RenderOpts::default())
}

/// [`place_slide`] with the render options the slide was drawn with, so date fields take the same
/// date and time as the raster (`opts.now`).
pub fn place_slide_with(pres: &Presentation, index: usize, opts: &crate::RenderOpts) -> Placed {
    let mut out = Placed::default();
    let Some(slide) = pres.slides.get(index) else { return out };
    let Some(rctx) = Ctx::for_slide(pres, slide) else { return out };
    let fields = SlideFields::new(pres.slide_number(index), pres.header_footer.footer_text.clone(), opts);
    let (show_layout, show_master) = resolve::show_master_shapes(slide, rctx.layout);
    if show_master {
        let mctx = Ctx::for_master(pres, rctx.master);
        for s in rctx.master.shapes.iter().filter(|s| s.ph.is_none()) {
            place(&mut out, &mctx, &fields, s, Affine::IDENTITY, 0, None, false);
        }
    }
    if show_layout && let Some(l) = rctx.layout {
        let lctx = Ctx::for_layout(pres, rctx.master, l);
        for s in l.shapes.iter().filter(|s| s.ph.is_none()) {
            place(&mut out, &lctx, &fields, s, Affine::IDENTITY, 0, None, false);
        }
    }
    for s in &slide.shapes {
        place(&mut out, &rctx, &fields, s, Affine::IDENTITY, 0, None, true);
    }
    out
}

/// The header, date, footer and page-number text of a notes or handout `master`, laid out in its
/// placeholders (master points) with their own formatting and wrapping, for page `n`. The page
/// number placeholder shows `n` in its first run's formatting.
pub fn place_master_texts(pres: &Presentation, master: &deckcraft_model::Master, n: usize) -> Vec<PlacedText> {
    use deckcraft_model::PhType;
    let mut out = Placed::default();
    let ctx = Ctx::for_master(pres, master);
    let fields = SlideFields::new(u32::try_from(n).unwrap_or(u32::MAX), pres.header_footer.footer_text.clone(), &crate::RenderOpts::default());
    for s in master.shapes.iter().filter(|s| matches!(s.ph_type(), Some(PhType::Header | PhType::Date | PhType::Footer | PhType::SlideNum))) {
        let mut s = s.clone();
        if s.ph_type() == Some(PhType::SlideNum) {
            let mut body = s.text.clone().unwrap_or_default();
            let props =
                body.paragraphs.first().and_then(|p| p.runs.first().map(|r| r.props.clone()).or(Some(p.end_props.clone()))).unwrap_or_default();
            let mut para = body.paragraphs.first().cloned().unwrap_or_default();
            para.runs = vec![deckcraft_model::text::Run::with(n.to_string(), props)];
            body.paragraphs = vec![para];
            s.text = Some(body);
        }
        place(&mut out, &ctx, &fields, &s, Affine::IDENTITY, 0, None, false);
    }
    out.texts
}

/// `group` is the index in `out.shapes` of the enclosing group; `own` is true for the slide's own
/// shapes (recorded in `out.shapes`), false for the layout's and master's.
#[allow(clippy::too_many_arguments)]
fn place(out: &mut Placed, rctx: &Ctx, fields: &SlideFields, s: &Shape, parent: Affine, depth: usize, group: Option<usize>, own: bool) {
    if depth > 32 || s.hidden {
        return;
    }
    let x = resolve::xfrm(rctx, s);
    if !x.is_finite() {
        return;
    }
    let m = parent * x.affine();
    let rect = m.transform_rect_bbox(Rect::new(0.0, 0.0, x.w, x.h));
    if let Some(link) = &s.click {
        out.links.push(PlacedLink { rect, link: link.clone(), shape: s.id, text: false });
    }
    let me = if own {
        out.shapes.push(PlacedShape {
            id: s.id,
            parent: group,
            is_group: matches!(s.kind, ShapeKind::Group { .. }),
            rect,
            link: s.click.clone(),
            vector: None,
            picture: None,
            ink: rect,
        });
        Some(out.shapes.len() - 1)
    } else {
        None
    };
    match &s.kind {
        ShapeKind::Group { children, child } => {
            let ch = Rect::new(child.x, child.y, child.x + child.w, child.y + child.h);
            let gm = parent * deckcraft_geom::group_child_affine(&x, ch);
            for c in children {
                place(out, rctx, fields, c, gm, depth + 1, me, own);
            }
        }
        ShapeKind::Table(t) => {
            // Cell text, laid out exactly as the table draws it.
            // The table's style is looked up once, not once per cell.
            let def = table::resolve_style(rctx, t);
            // A plain table (solid fills, plain borders) is drawn by a PDF export as paths; its cell
            // text then goes over them as glyphs.
            let paths = me.filter(|_| group.is_none() && depth == 0).and_then(|at| {
                let paths = table::vector_paths(rctx, t, m, fields)?;
                let covered = table::cell_rects(t, &table::row_heights(rctx, t, fields)).into_iter().map(|(_, _, r)| r).reduce(|a, b| a.union(b))?;
                out.shapes[at].ink = m.transform_rect_bbox(covered).inflate(1.0, 1.0);
                out.shapes[at].vector = Some(paths);
                Some(())
            });
            let plain = paths.is_some();
            for (r, c, rect) in table::cell_rects(t, &table::row_heights(rctx, t, fields)) {
                let Some(cell) = t.cell(r, c).filter(|cell| !cell.text.is_empty()) else { continue };
                let body = table::cell_body_with_def(rctx, def, t, r, c, cell);
                let tmp = Shape::table_cell(body.clone());
                place_text(out, rctx, fields, s.id, &tmp, &body, rect, m, own, plain);
            }
        }
        ShapeKind::Chart(_) | ShapeKind::Ink { .. } => {}
        _ => {
            if let Some(at) = me.filter(|_| group.is_none() && depth == 0 && matches!(s.kind, ShapeKind::Picture { .. })) {
                let (picture, ink) = vector_picture(rctx, s, m, x.w, x.h);
                out.shapes[at].picture = picture;
                out.shapes[at].ink = ink;
            }
            if let Some(at) = me.filter(|_| group.is_none() && depth == 0 && matches!(s.kind, ShapeKind::Shape)) {
                let (vector, ink) = vector_paths(rctx, s, m, x.w, x.h);
                out.shapes[at].vector = vector;
                out.shapes[at].ink = ink.unwrap_or(rect);
            }
            let Some(body) = s.text.as_ref().filter(|b| !b.is_empty()) else { return };
            // Placed space is slide points, so `m` is also the shape's transform relative to them.
            let (tw, th, tm) = text_space(m, m, depth, x.w, x.h);
            let tr = shape_geometry(s, tw, th).text_rect;
            // Text the renderer draws on its own, in a layer or a transform of the shape's (a group, a
            // shape effect, a 3-D camera, warped text), stays in the raster.
            let (fx, _) = resolve::effects(rctx, s);
            // Text clipped at the shape's box (`vertOverflow`/`horzOverflow` = clip) is cut by the
            // renderer, which glyphs laid over it would not be.
            let clipped = {
                let bp = resolve::body(rctx, s);
                let clip = Some(deckcraft_model::text::TextOverflow::Clip);
                bp.vert_overflow == clip || bp.horz_overflow == clip
            };
            let vector = own
                && !clipped
                && group.is_none()
                && matches!(s.kind, ShapeKind::Shape)
                && fx.is_none_or(|e| e.is_empty())
                && crate::camera_turn(rctx, s, x.w, x.h).is_none()
                && crate::text_draw::text_warp(rctx, s, tr).is_none();
            place_text(out, rctx, fields, s.id, s, body, tr, tm, own, vector);
        }
    }
}

/// A plain shape's paths in slide points, and the box it draws in (line and effects included).
/// The paths are `None` unless the renderer draws the shape as nothing but a solid fill and a solid,
/// undashed, single, centred line, with no effect, camera, arrowhead or placeholder prompt: what a
/// PDF can hold as vector art and look the same.
fn vector_paths(rctx: &Ctx, s: &Shape, m: Affine, w: f64, h: f64) -> (Option<Vec<VectorPath>>, Option<Rect>) {
    use deckcraft_model::style::{Compound, Fill, Line, LineAlign, LineJoin};
    let (fx, _) = resolve::effects(rctx, s);
    let (fill, fill_ph) = resolve::fill(rctx, s);
    let (line, line_ph) = resolve::line(rctx, s);
    let reach = crate::extent::spill(Some(&line), fx.as_ref(), w, h);
    let ink = m.transform_rect_bbox(Rect::new(0.0, 0.0, w, h).inflate(reach, reach));
    let plain_fx = fx.as_ref().is_none_or(|e| e.is_empty());
    let empty_ph = s.ph.is_some() && s.text.as_ref().is_none_or(TextBody::is_empty);
    let line_on = line.fill.as_ref().is_some_and(|f| !f.is_none());
    let fill_ok = fill.as_ref().is_none_or(|f| matches!(f, Fill::None | Fill::Solid { .. }) || linear_gradient(f, m));
    let line_ok = !line_on
        || (matches!(line.fill, Some(Fill::Solid { .. }))
            && line.dash.as_ref().is_none_or(|d| d.pattern().is_empty())
            && line.head.as_ref().is_none_or(|e| e.kind == "none")
            && line.tail.as_ref().is_none_or(|e| e.kind == "none")
            && line.compound.is_none_or(|c| c == Compound::Single)
            && line.align.is_none_or(|a| a == LineAlign::Center));
    if !plain_fx || empty_ph || !fill_ok || !line_ok || crate::camera_turn(rctx, s, w, h).is_some() || s.is_line() {
        return (None, Some(ink));
    }
    let geo = shape_geometry(s, w, h);
    if geo.is_open() || !geo.paths.iter().all(|p| p.path.is_finite()) || !ink.is_finite() || ink.width().max(ink.height()) > 20_000.0 {
        return (None, Some(ink));
    }
    let line = match (&s.geom, line.join) {
        (deckcraft_model::Geom::Preset { name, .. }, None) if deckcraft_geom::preset::mitred_by_default(name) => {
            Line { join: Some(LineJoin::Miter), ..line }
        }
        _ => line,
    };
    let stroke = line_on.then(|| match &line.fill {
        Some(Fill::Solid { color }) => Some(VectorStroke {
            color: rctx.color(color, line_ph),
            width: line.width.unwrap_or(0.75).max(0.0).max(0.2),
            cap: line.cap.unwrap_or_default(),
            join: line.join.unwrap_or_default(),
        }),
        _ => None,
    });
    let stroke = stroke.flatten();
    let mut out = Vec::new();
    for sp in &geo.paths {
        let color = match (&fill, sp.fill) {
            (Some(Fill::Solid { color }), mode) if mode != crate::FillMode::None => Some(crate::geometry::shade(rctx.color(color, fill_ph), mode)),
            _ => None,
        };
        let gradient = match (&fill, sp.fill) {
            (Some(Fill::Gradient(g)), mode) if mode != crate::FillMode::None => {
                Some(vector_gradient(rctx, g, fill_ph, mode, Rect::new(0.0, 0.0, w, h), m))
            }
            _ => None,
        };
        let stroked = if sp.stroke { stroke.clone() } else { None };
        if color.is_none() && gradient.is_none() && stroked.is_none() {
            continue;
        }
        out.push(VectorPath { path: m * sp.path.clone(), fill: color.filter(|c| c.a > 0), gradient, even_odd: sp.even_odd, stroke: stroked });
    }
    (Some(out), Some(ink))
}

/// Whether `fill` is a linear or circular gradient a PDF can draw as the renderer does: laid out
/// with the shape (so no `rotWithShape="0"` on a turned or flipped shape) and with at least one stop.
fn linear_gradient(fill: &deckcraft_model::style::Fill, m: Affine) -> bool {
    use deckcraft_model::style::{Fill, GradientShape};
    let Fill::Gradient(g) = fill else { return false };
    let c = m.as_coeffs();
    let turned = c[1].abs() > 1e-9 || c[2].abs() > 1e-9 || c[0] < 0.0 || c[3] < 0.0;
    let kind = matches!(&g.shape, GradientShape::Linear { .. }) || matches!(&g.shape, GradientShape::Path { path, .. } if path == "circle");
    kind && !g.stops.is_empty() && (g.rotate_with_shape || !turned) && m.determinant().abs() > 1e-12
}

/// The renderer's gradient (`paint::fill_path`): a linear one spans the tile box along the angle, a
/// circular one runs from its focus to the circle around the tile, with the stops ramped like
/// PowerPoint's.
fn vector_gradient(
    rctx: &Ctx,
    g: &deckcraft_model::style::Gradient,
    ph: Option<deckcraft_color::Rgba>,
    mode: crate::FillMode,
    bounds: Rect,
    m: Affine,
) -> VectorGradient {
    use deckcraft_model::style::GradientShape;
    let tile = crate::paint::tile_box(bounds, g.tile);
    let mut stops: Vec<(f64, deckcraft_color::Rgba)> =
        g.stops.iter().map(|s| (s.pos.clamp(0.0, 1.0), crate::geometry::shade(rctx.color(&s.color, ph), mode))).collect();
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    let kind = match &g.shape {
        GradientShape::Path { focus, .. } => {
            let (focus, center, radius) = crate::paint::circle_of(*focus, bounds, tile);
            VectorGradientKind::Radial { focus, center, radius }
        }
        GradientShape::Linear { angle, .. } => {
            let a = angle.to_radians();
            let (dx, dy) = (a.cos(), a.sin());
            let c = tile.center();
            let half = (tile.width() * dx.abs() + tile.height() * dy.abs()) / 2.0;
            VectorGradientKind::Linear {
                from: kurbo::Point::new(c.x - dx * half, c.y - dy * half),
                to: kurbo::Point::new(c.x + dx * half, c.y + dy * half),
            }
        }
    };
    VectorGradient { kind, to_slide: m, stops: crate::ramp::expand(&stops) }
}

/// A picture shape's image placement when the renderer draws it as the image alone: a plain
/// rectangle, stretched, no effect, line, fill, recolouring, artistic effect, SVG or metafile.
fn vector_picture(rctx: &Ctx, s: &Shape, m: Affine, w: f64, h: f64) -> (Option<VectorPicture>, Rect) {
    use deckcraft_model::style::{Fill, PictureAdjust, PictureMode};
    let (fx, _) = resolve::effects(rctx, s);
    let (line, _) = resolve::line(rctx, s);
    let (fill, _) = resolve::fill(rctx, s);
    let reach = crate::extent::spill(Some(&line), fx.as_ref(), w, h);
    let ink = m.transform_rect_bbox(Rect::new(0.0, 0.0, w, h).inflate(reach, reach));
    let ShapeKind::Picture { fill: pf } = &s.kind else { return (None, ink) };
    let plain_geom = matches!(&s.geom, deckcraft_model::Geom::Preset { name, .. } if name == "rect");
    let bare = fx.as_ref().is_none_or(|e| e.is_empty())
        && line.fill.as_ref().is_none_or(Fill::is_none)
        && fill.as_ref().is_none_or(Fill::is_none)
        && s.fill.is_none();
    let PictureMode::Stretch { fill_rect } = &pf.mode else { return (None, ink) };
    let Some(item) = rctx.pres.media(pf.media) else { return (None, ink) };
    let raster = !crate::svg::is_svg(&item.data) && !crate::metafile::is_metafile(&item.data);
    let alpha = pf.alpha.unwrap_or(1.0).clamp(0.0, 1.0);
    if !(plain_geom
        && bare
        && raster
        && pf.adjust == PictureAdjust::default()
        && pf.artistic.is_none()
        && pf.svg.is_none()
        && !pf.upright
        && crate::camera_turn(rctx, s, w, h).is_none()
        && w > 0.0
        && h > 0.0
        && m.as_coeffs().iter().all(|c| c.is_finite()))
    {
        return (None, ink);
    }
    let [l, t, r, b] = *fill_rect;
    let clip = Rect::new(0.0, 0.0, w, h);
    let inner = Rect::new(l * w, t * h, w - r * w, h - b * h);
    let dest = crate::crop_dest(inner, pf.crop);
    if !dest.is_finite() || dest.width() <= 0.0 || dest.height() <= 0.0 {
        return (None, ink);
    }
    (Some(VectorPicture { media: pf.media, dest, clip, transform: m, alpha }), ink)
}

/// The indices into `placed.shapes` of the slide's own plain shapes a PDF export can draw as vector
/// paths over the raster instead of in it. `vector_text` is [`vector_texts`]: a shape with text
/// qualifies only when all of its text is vector too. The paths go over the whole raster, so a
/// shape qualifies only if no shape drawn after it that stays in the raster reaches it.
pub fn vector_shapes(placed: &Placed, vector_text: &[usize]) -> Vec<usize> {
    let text_ok = |id: ShapeId| placed.texts.iter().enumerate().filter(|(_, t)| t.shape == id).all(|(i, _)| vector_text.contains(&i));
    let mut ok = vec![false; placed.shapes.len()];
    for i in (0..placed.shapes.len()).rev() {
        let s = &placed.shapes[i];
        if (s.vector.is_none() && s.picture.is_none()) || !text_ok(s.id) {
            continue;
        }
        let reach = s.ink.inflate(2.0, 2.0);
        ok[i] = !placed.shapes[i + 1..].iter().enumerate().any(|(k, o)| !o.is_group && !ok[i + 1 + k] && o.ink.intersect(reach).area() > 0.0);
    }
    ok.iter().enumerate().filter(|(_, v)| **v).map(|(i, _)| i).collect()
}

/// Whether a layout is plain filled text: glyphs of one solid colour with no outline, gradient, shadow
/// or glow, no synthesised bold or italic, no upright vertical text, and only straight lines.
fn plain_layout(l: &TextLayout) -> bool {
    use deckcraft_text::DecoLine;
    l.runs
        .iter()
        .all(|r| r.gradient.is_none() && r.outline.is_none() && r.effects.is_none() && !r.fake_bold && !r.fake_italic && !r.upright && r.alpha > 0.0)
        && l.decos.iter().all(|d| !matches!(d.line, DecoLine::Wave { .. }))
}

/// The indices into `placed.texts` of the texts a PDF export can draw as vector glyphs instead of
/// raster: the slide's own plain texts that no shape drawn after them reaches, since the glyphs go
/// over the whole raster.
pub fn vector_texts(placed: &Placed) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, t) in placed.texts.iter().enumerate() {
        if !t.own || !t.vector {
            continue;
        }
        let Some(at) = placed.shapes.iter().position(|s| s.id == t.shape) else { continue };
        let Some(bounds) = t.layout.lines.iter().filter_map(crate::text_draw::line_bounds).reduce(|a, b| a.union(b)) else { continue };
        let bounds = t.transform.transform_rect_bbox(bounds).inflate(2.0, 2.0);
        let covered = placed.shapes[at + 1..].iter().any(|s| !s.is_group && s.rect.intersect(bounds).area() > 0.0);
        if !covered {
            out.push(i);
        }
    }
    out
}

/// Lay out `body` in text rect `tr` of shape `s` (text-local → slide `m`) and record it and its hyperlinks.
#[allow(clippy::too_many_arguments)]
fn place_text(
    out: &mut Placed,
    rctx: &Ctx,
    fields: &SlideFields,
    owner: ShapeId,
    s: &Shape,
    body: &TextBody,
    tr: Rect,
    m: Affine,
    own: bool,
    vector: bool,
) {
    let layout = deckcraft_text::layout(rctx, s, body, &Opts { rect: tr, fields, prompt_color: None, no_shrink: false });
    let m = crate::layout_transform(m, tr, &layout);
    // Field runs carry their saved text (`‹#›`); the layout drew their values, so the body that
    // goes with it (character offsets, text layer) must hold the same values.
    let mut placed = body.clone();
    for (pi, para) in body.paragraphs.iter().enumerate() {
        for (ri, run) in para.runs.iter().enumerate() {
            let RunKind::Field { field } = &run.kind else { continue };
            let lang = resolve::run(rctx, s, para, &run.props).lang;
            if let Some(v) = fields.field_in(field, lang.as_deref())
                && let Some(out_run) = placed.paragraphs.get_mut(pi).and_then(|p| p.runs.get_mut(ri))
            {
                out_run.text = v;
                out_run.kind = RunKind::Text;
            }
        }
    }
    // Text hyperlinks: one box per line segment of a linked run.
    for run in layout.runs.iter().filter(|r| r.link && !r.glyphs.is_empty()) {
        let Some(link) = run_link(&placed, run.para, run.chars.0) else { continue };
        let Some(line) = layout.lines.iter().find(|l| l.para == run.para && l.start <= run.chars.0 && run.chars.0 <= l.end) else { continue };
        // The run's visual extent (right-to-left runs run from right to left).
        let first = run.glyphs.first().map(|g| g.1).unwrap_or(0.0);
        let (x0, x1) = line.span(run.chars.0, run.chars.1).unwrap_or((first, first));
        let r = Rect::new(x0, line.top, x1, line.bottom);
        out.links.push(PlacedLink { rect: m.transform_rect_bbox(r), link, shape: owner, text: true });
    }
    let vector = vector && plain_layout(&layout);
    out.texts.push(PlacedText { layout, transform: m, body: placed, shape: owner, own, vector });
}

/// The size and transform a shape's text is set in. `rel` is the shape's transform relative to
/// slide points and `m` the one its text is drawn under; `depth` is its group nesting. Inside a
/// group whose child coordinates scale the shape, the text is set at the shape's size in slide
/// points under `m` with that scale taken out, so insets and font sizes stay in points; otherwise
/// in `w` × `h` under `m` itself.
pub(crate) fn text_space(rel: Affine, m: Affine, depth: usize, w: f64, h: f64) -> (f64, f64, Affine) {
    let c = rel.as_coeffs();
    let (sx, sy) = (c[0].hypot(c[1]), c[2].hypot(c[3]));
    let ok = |k: f64| k.is_finite() && k > 1e-9;
    if depth == 0 || !ok(sx) || !ok(sy) || ((sx - 1.0).abs() < 1e-9 && (sy - 1.0).abs() < 1e-9) {
        return (w, h, m);
    }
    let (tw, th) = (w * sx, h * sy);
    if !tw.is_finite() || !th.is_finite() {
        return (w, h, m);
    }
    (tw, th, m * Affine::scale_non_uniform(1.0 / sx, 1.0 / sy))
}

/// The hyperlink of the model run containing character `at` of paragraph `para`.
fn run_link(body: &TextBody, para: usize, at: usize) -> Option<Hyperlink> {
    let p = body.paragraphs.get(para)?;
    let mut pos = 0;
    for r in &p.runs {
        let n = r.char_len();
        if at < pos + n.max(1) {
            return r.props.link.clone();
        }
        pos += n;
    }
    None
}

/// The outlines of shape `s`'s text as drawn, in the space `m` maps shape-local points to, and
/// the colour of its first visible run: what Merge Shapes turns letters into. Empty when the
/// shape has no text.
pub fn text_outline(rctx: &Ctx, s: &Shape, m: Affine) -> (kurbo::BezPath, Option<deckcraft_color::Rgba>) {
    let mut out = kurbo::BezPath::new();
    let Some(body) = s.text.as_ref().filter(|b| !b.is_empty()) else { return (out, None) };
    let x = resolve::xfrm(rctx, s);
    let tr = shape_geometry(s, x.w, x.h).text_rect;
    let layout = deckcraft_text::layout(rctx, s, body, &Opts { rect: tr, fields: &deckcraft_text::NoFields, prompt_color: None, no_shrink: false });
    let m = crate::layout_transform(m, tr, &layout);
    let mut first = None;
    for run in &layout.runs {
        let k = run.size / run.face.upem.max(1.0);
        let skew = if run.fake_italic { Affine::new([1.0, 0.0, -0.2, 1.0, 0.0, 0.0]) } else { Affine::IDENTITY };
        for (gid, gx, gy) in &run.glyphs {
            let path = crate::glyph(&run.face, *gid);
            if path.elements().is_empty() {
                continue;
            }
            if first.is_none() && run.color.a > 0 {
                first = Some(run.color);
            }
            let at = m * crate::glyph_place(run, *gid, *gx, *gy) * skew * Affine::scale(k);
            out.extend(path.elements().iter().map(|e| at * *e));
        }
    }
    (out, first)
}
