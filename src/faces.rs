//! The side faces of the main extrusion: which ones show, and their two tones.

use serde_json::Value;

use crate::geom::*;
use crate::output::*;
use crate::paint::*;

/// The two cardinal directions bracketing `angle_deg` (`d1`, then `d2 = d1 + 90°`): the two
/// families of faces a cavalier-perspective extrusion at that angle shows on its lateral surface
/// (e.g. 225° brackets to South, then West). `None` at an exact cardinal angle (0/90/180/270°):
/// the whole lateral surface is then a single face, no split needed.
pub(crate) fn face_family(angle_deg: f64) -> Option<(f64, f64)> {
    let q = angle_deg.rem_euclid(360.0) / 90.0;
    if (q - q.round()).abs() < 1e-9 {
        return None;
    }
    let d1 = 90.0 * q.floor();
    Some((d1, (d1 + 90.0).rem_euclid(360.0)))
}

/// How the side faces are shown: which ones are kept and which tone each gets.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    /// [`face_family`] of `angle`: the two visible cardinal faces, `None` for one uniform tone.
    pub(crate) face: Option<(f64, f64)>,
    /// The extrusion's own compass angle.
    pub(crate) angle: f64,
    /// Which of the two faces is the darker one: the one nearer this bearing (see [`face_tone`]).
    pub(crate) dark_reference: f64,
    /// The outward bearing where the tone changes from dark to light (see [`tone_split`]).
    pub(crate) split: f64,
    /// The cast shadow's own offset (angle and distance), when there is one: see [`shade_band`].
    pub(crate) shade: Option<P>,
    /// How far (0 to 1) diagonal strokes' extrusion is brought to the stems' apparent depth: see
    /// [`depth_offsets`].
    pub(crate) optical: f64,
}

impl Look {
    /// One uniform tone, nothing pruned (the cast shadow's own bands).
    pub(crate) fn uniform() -> Self {
        Self { face: None, angle: 0.0, dark_reference: 0.0, split: 0.0, shade: None, optical: 0.0 }
    }

    /// The look of an extrusion at `angle`, with a cast shadow at `(angle, distance)` or none.
    pub(crate) fn new(angle: f64, shadow: Option<(f64, f64)>) -> Self {
        let face = face_family(angle);
        let shadow_angle = shadow.map(|(a, _)| a);
        let dark_reference = shadow_angle.unwrap_or(180.0);
        let split = face.map(|(d1, d2)| tone_split(d1, d2, shadow_angle)).unwrap_or(0.0);
        Self { face, angle, dark_reference, split, shade: shadow.map(|(a, d)| compass_offset(a, d)), optical: 0.0 }
    }

    pub(crate) fn with_optical(self, optical: f64) -> Self {
        Self { optical: optical.clamp(0.0, 1.0), ..self }
    }
}

/// `x` eased from 0 (at `a` or below) to 1 (at `b` or above).
fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let s = ((x - a) / (b - a)).clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

/// How much deeper a stroke running along `e` is extruded by the optical correction (`k`, 0 to
/// 1): a band looks as thick as the extrusion is long across its edge, `thickness` against the
/// stems' `stems`; a diagonal's is brought `k` of the way to the stems'. It eases in from
/// horizontal and vertical (about 15°), out for edges that run close to the extrusion (their band
/// barely shows and would need a huge depth), and out for edges shorter than the extrusion `len`
/// itself (a serif's facets, not a stroke): no jumps from one facet to the next.
fn optical_factor(e: P, dir: P, stems: f64, len: f64, k: f64) -> f64 {
    let l = (e.0 * e.0 + e.1 * e.1).sqrt();
    if l < 1e-12 || stems < 1e-12 {
        return 1.0;
    }
    let u = (e.0 / l, e.1 / l);
    let diagonal = smoothstep(0.0, 0.26, u.0.abs().min(u.1.abs()));
    let stroke = smoothstep(0.5 * len, len, l);
    let t = cross(u, dir).abs() / stems;
    let thin = (1.0 / t.max(1e-9) - 1.0).min(2.0);
    1.0 + k * diagonal * stroke * smoothstep(0.15, 0.4, t) * thin
}

/// The optical correction: where each anchor of `sp` ends up on the back face, as an offset from
/// it. Each straight edge's back edge is moved to the depth [`optical_factor`] gives it (curves
/// keep the plain depth), and each anchor goes where its two edges' back edges meet (a curve's
/// along its tangent; halfway between their depths where they run on smoothly): stems and bases
/// keep their plain depth and straight back edges, serifs and brackets follow their neighbours.
pub(crate) fn depth_offsets(sp: &Value, offset: P, look: &Look) -> Vec<P> {
    let anchors = sp.get("anchors").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let n = anchors.len();
    let len = (offset.0 * offset.0 + offset.1 * offset.1).sqrt();
    if look.optical <= 0.0 || n < 2 || len < 1e-9 {
        return vec![offset; n];
    }
    let closed = sp.get("closed").and_then(Value::as_bool).unwrap_or(false);
    let dir = (offset.0 / len, offset.1 / len);
    let stems = (dir.0.abs() + dir.1.abs()) / 2.0;
    let scaled = |f: f64| (offset.0 * f, offset.1 * f);
    let get = |i: usize, key: &str| anchors.get(i % n).and_then(|a| point(a, key));
    // The edge from anchor `i` to the next: its factor, 1 for a curve.
    let edge_factor = |i: usize| match (get(i, "p"), get(i + 1, "p"), get(i, "out").or_else(|| get(i + 1, "in"))) {
        (Some(a), Some(b), None) => optical_factor((b.0 - a.0, b.1 - a.1), dir, stems, len, look.optical),
        _ => 1.0,
    };
    (0..n)
        .map(|i| {
            let Some(p) = get(i, "p") else { return offset };
            let (has_in, has_out) = (closed || i > 0, closed || i + 1 < n);
            // Each edge's direction right at this anchor: its handle, else the next control point.
            let e_in = has_in
                .then(|| get(i, "in").or_else(|| get(i + n - 1, "out")).or_else(|| get(i + n - 1, "p")))
                .flatten()
                .map(|f| (p.0 - f.0, p.1 - f.1));
            let e_out =
                has_out.then(|| get(i, "out").or_else(|| get(i + 1, "in")).or_else(|| get(i + 1, "p"))).flatten().map(|t| (t.0 - p.0, t.1 - p.1));
            let f_in = if has_in { edge_factor(i + n - 1) } else { 1.0 };
            let f_out = if has_out { edge_factor(i) } else { 1.0 };
            let (e_in, e_out) = match (e_in, e_out) {
                (Some(a), Some(b)) => (a, b),
                (Some(_), None) => return scaled(f_in),
                (None, Some(_)) => return scaled(f_out),
                (None, None) => return offset,
            };
            let fallback = scaled((f_in + f_out) / 2.0);
            if (f_in - f_out).abs() < 1e-9 {
                return fallback;
            }
            // Where the two back edges meet: o_in + s·e_in = o_out + r·e_out.
            let det = cross(e_in, e_out);
            if det.abs() < 0.05 * e_in.0.hypot(e_in.1) * e_out.0.hypot(e_out.1) {
                return fallback;
            }
            let (o_in, o_out) = (scaled(f_in), scaled(f_out));
            let s = cross((o_out.0 - o_in.0, o_out.1 - o_in.1), e_out) / det;
            let meet = (o_in.0 + s * e_in.0, o_in.1 + s * e_in.1);
            // A very sharp corner would throw it far away: keep it near the plain depth instead.
            if (meet.0 - fallback.0).hypot(meet.1 - fallback.1) > 0.75 * len { fallback } else { meet }
        })
        .collect()
}

/// The outward bearing where a curved face changes tone, between the two visible cardinals
/// `d1`/`d2`: where the cast shadow's own outline touches the face (its tangent is parallel to the
/// shadow direction, outward bearing `shadow ± 90°`), so the tone change and the shadow's edge
/// start at the same point; else (no shadow, or that point isn't between the two faces) halfway.
pub(crate) fn tone_split(d1: f64, d2: f64, shadow_angle: Option<f64>) -> f64 {
    let between = |c: f64| circ_dist360(c, d1) < 90.0 && circ_dist360(c, d2) < 90.0;
    shadow_angle
        .into_iter()
        .flat_map(|s| [(s + 90.0).rem_euclid(360.0), (s - 90.0).rem_euclid(360.0)])
        .find(|&c| between(c))
        .unwrap_or((d1 + 45.0).rem_euclid(360.0))
}

/// `a - b` as a signed angle in `(-180, 180]`.
fn signed_diff(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    if d > 180.0 { d - 360.0 } else { d }
}

/// The true, outward-facing direction a boundary edge running along `tangent` points: a wall
/// faces the direction perpendicular to its own edge's tangent, on whichever side is away from the
/// filled solid material. `dominant_sign` must be the WHOLE OBJECT's own dominant winding sign
/// (its largest-area subpath's, [`signed_area_json`]) — NEVER this one edge's own subpath's sign.
/// A counter/hole is deliberately wound opposite the outer ring it sits inside (that's what makes
/// it subtract under the nonzero fill rule), but "outward" is a property of the WHOLE compound
/// shape's rotation convention, shared by the outer ring and every one of its counters alike: which
/// of the two perpendiculars is "outward" for a given tangent only depends on whether the outer
/// ring itself happens to be wound clockwise or counter-clockwise, not on each individual
/// subpath's own sign (hand-verified both ways: a counter's own edges correctly face into their
/// own hole this way, which a per-subpath sign gets backwards — it would instead face every
/// counter's walls into the solid, hiding them entirely behind the back face and the shadow).
pub(crate) fn outward_bearing(tangent: P, dominant_sign: f64) -> f64 {
    (bearing(tangent) - 90.0 * dominant_sign.signum()).rem_euclid(360.0)
}

/// The direction [`outward_bearing`] gives, unnormalized, without trigonometry.
pub(crate) fn outward_vec(tangent: P, dominant_sign: f64) -> P {
    if dominant_sign.signum() > 0.0 { (tangent.1, -tangent.0) } else { (-tangent.1, tangent.0) }
}

/// `None` to drop this boundary piece entirely: its outward direction is more than 90° away from
/// the extrusion's own `angle` (true back-face-culling: an edge is only ever revealed if the
/// offset pushes at least partly "into" the gap it would open up) — keeping only what's actually
/// shown lightens the output as well as the work. Else the tone to paint the kept piece with:
/// `None` for a single uniform tone when `face` is `None` itself (an exact cardinal angle: nothing
/// is pruned then, the whole lateral surface is one face), else `Some(true)` for a piece on the
/// same side of `look.split` as whichever of [`face_family`]'s `d1`/`d2` sits closer to
/// `dark_reference` (darker), `Some(false)` for the other side (lighter). `dark_reference` is the
/// cast shadow's own angle when there is one (the shadow stands in for the scene's light, from the
/// opposite direction: the face nearest the shadow's own direction is the one turned away from
/// that light, hence darker) or due South otherwise. `dominant_sign`: see [`outward_bearing`].
pub(crate) fn face_tone(tangent: P, dominant_sign: f64, look: &Look) -> Option<Option<bool>> {
    let Some((d1, d2)) = look.face else { return Some(None) };
    let normal = outward_bearing(tangent, dominant_sign);
    if circ_dist360(normal, look.angle) > 90.0 {
        return None;
    }
    let dark = if circ_dist360(d1, look.dark_reference) <= circ_dist360(d2, look.dark_reference) { d1 } else { d2 };
    Some(Some(signed_diff(normal, look.split) * signed_diff(dark, look.split) > 0.0))
}

/// The back duplicate, the side bands (each tagged with its own projection along the offset
/// direction for a GLOBAL back-to-front sort across every letter's bands, see [`run`]), and the
/// unchanged front object. At a diagonal `angle`, the bands split into two cavalier-perspective
/// tones (see [`face_family`]): `side_amt` plus or minus half of `contrast`, assigned by
/// `dark_reference` (see [`face_tone`]). `paint` is the paint the faces are shaded from (see
/// [`crate::base_paint`]).
pub(crate) fn extrude_one(
    obj: &Value,
    paint: &Value,
    offset: P,
    side_amt: f64,
    contrast: f64,
    look: &Look,
) -> (Option<OutItem>, Vec<(f64, OutItem)>, Option<OutItem>) {
    let Some(subpaths) = obj["path"]["subpaths"].as_array() else { return (None, vec![], None) };
    let rule: &'static str = if obj["fillRule"].as_str() == Some("evenodd") { "evenodd" } else { "nonzero" };
    let kind: &'static str = if obj["type"].as_str() == Some("compound") { "compound" } else { "path" };
    let side_fill = darkened(paint, side_amt);
    let tone_fills = look
        .face
        .map(|_| (darkened(paint, (side_amt + contrast / 2.0).clamp(0.0, 1.0)), darkened(paint, (side_amt - contrast / 2.0).clamp(0.0, 1.0))));
    // Every subpath's own outward direction is found relative to the OBJECT's dominant winding
    // (the actual outer contour's), never its own raw sign: a counter/hole is deliberately wound
    // opposite the outer ring, but it still needs the outer's own rotation convention to find which
    // side of IT faces away from the solid material (see `outward_bearing`'s doc comment).
    let dominant_sign = subpaths.iter().map(signed_area_json).max_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(1.0);

    let len = (offset.0 * offset.0 + offset.1 * offset.1).sqrt().max(1e-9);
    let dir = (offset.0 / len, offset.1 / len);
    let back: Vec<OutSubpath> = subpaths.iter().map(|sp| shift_subpath_by(sp, &depth_offsets(sp, offset, look))).collect();
    let back = OutItem::New(NewObj { kind, path: OutPathData { subpaths: back }, fill_rule: rule, fills: [side_fill.clone()] });

    let fill_for = |tone: Option<bool>| match (tone, &tone_fills) {
        (Some(true), Some((tone1, _))) => tone1.clone(),
        (Some(false), Some((_, tone2))) => tone2.clone(),
        _ => side_fill.clone(),
    };
    let outline = Outline::new(subpaths, dominant_sign);
    let bands = subpaths
        .iter()
        .flat_map(|sp| bands_for_subpath(sp, offset, dominant_sign, look, &outline))
        .map(|(sp, tone)| {
            let p = projection(&sp, dir);
            let fill = fill_for(tone);
            (p, OutItem::New(NewObj { kind: "path", path: OutPathData { subpaths: vec![sp] }, fill_rule: "nonzero", fills: [fill] }))
        })
        .collect();

    (Some(back), bands, obj.get("id").map(|id| OutItem::Kept { id: id.clone() }))
}

/// One quadrilateral (or a few curved bands, when the edge is a curve) per boundary edge of `sp`,
/// filling the gap between it and its copy offset by `offset`, each tagged with which of the two
/// cavalier-perspective tones it belongs to (`None` when `face` is `None`: a single uniform tone),
/// or dropped entirely when `face` is `Some` and this piece faces the pair of cardinals the
/// extrusion doesn't reveal (see [`face_tone`]) — EXCEPT a run of consecutive dropped straight
/// edges whose own two flanking KEPT bands would otherwise overlap: such a run is replaced by one
/// band along its own straight-line chord instead (see [`bridge_runs`]). Dropping every edge of a
/// short, sharply-turning (reflex) notch independently can leave its two kept neighbours no
/// longer literally adjacent (they'd no longer share a drawn edge), which is what lets their own
/// swept bands cross each other there instead of meeting cleanly; actually checking whether that
/// crossing happens (not just guessing from the chord's own direction, which is iDENTICAL to the
/// dropped edge's own for a single-edge gap, and so never distinguishes the two cases) is what
/// tells a genuine reflex notch like that apart from an ordinary long run of hidden edges (e.g. a
/// square's whole far side), which must stay dropped, not bridged. `dominant_sign` is the whole
/// object's own dominant winding sign ([`signed_area_json`] of its largest-area subpath), not
/// `sp`'s own: see [`outward_bearing`]. With a cast shadow, a lit straight band also takes the
/// shade the rest of the letter (`outline`, see [`Outline`]) casts on it: see [`shade_band`] and
/// [`shade_curve`] (a curved band's).
pub(crate) fn bands_for_subpath(sp: &Value, offset: P, dominant_sign: f64, look: &Look, outline: &Outline) -> Vec<(OutSubpath, Option<bool>)> {
    let anchors = sp.get("anchors").and_then(Value::as_array).cloned().unwrap_or_default();
    let closed = sp.get("closed").and_then(Value::as_bool).unwrap_or(false);
    let n = anchors.len();
    if n < 2 {
        return vec![];
    }
    let segments = if closed { n } else { n - 1 };
    let edge_points = |i: usize| -> Option<(P, P)> {
        let (a, b) = (anchors.get(i % n)?, anchors.get((i + 1) % n)?);
        Some((point(a, "p")?, point(b, "p")?))
    };
    let is_dropped_straight = |i: usize| -> bool {
        let (Some(a), Some(b)) = (anchors.get(i % n), anchors.get((i + 1) % n)) else { return false };
        if point(a, "out").is_some() || point(b, "in").is_some() {
            // A curve's own pieces are classified individually below, not merged into a run: two
            // consecutive pieces of the SAME curve stay literally adjacent either way (they share
            // an exact split point), so they already tile without this fix being needed for them.
            return false;
        }
        let Some((pa, pb)) = edge_points(i) else { return false };
        face_tone((pb.0 - pa.0, pb.1 - pa.1), dominant_sign, look).is_none()
    };
    let depths = depth_offsets(sp, offset, look);
    let depth_at = |i: usize| depths.get(i % n).copied().unwrap_or(offset);
    bridge_runs(segments, closed, is_dropped_straight)
        .into_iter()
        .flat_map(|piece| match piece {
            BandPiece::Bridge(i0, i1) => {
                let (Some(a), Some(b)) = (anchors.get(i0 % n).and_then(|a| point(a, "p")), anchors.get(i1 % n).and_then(|a| point(a, "p"))) else {
                    return vec![];
                };
                let Some((d1, d2)) = look.face else { return vec![] };
                if a == b {
                    return vec![];
                }
                // Only actually bridge when skipping the run would otherwise make its two kept
                // neighbours cross: a plain quad for each (ignoring any curve handles, just an
                // approximation to decide whether to bridge at all).
                let quad = |(a, b): (P, P)| [a, b, add(b, offset), add(a, offset)];
                let (Some(before), Some(after)) = (edge_points((i0 + segments - 1) % segments).map(quad), edge_points(i1).map(quad)) else {
                    return vec![];
                };
                if !quads_overlap(&before, &after) {
                    return vec![];
                }
                let normal = outward_bearing((b.0 - a.0, b.1 - a.1), dominant_sign);
                let tone = Some(circ_dist360(normal, d1) <= circ_dist360(normal, d2));
                vec![(band_skewed(a, b, depth_at(i0), depth_at(i1)), tone)]
            }
            BandPiece::Edge(i) => {
                let Some(a) = anchors.get(i % n) else { return vec![] };
                let Some(b) = anchors.get((i + 1) % n) else { return vec![] };
                let (Some(pa), Some(pb)) = (point(a, "p"), point(b, "p")) else { return vec![] };
                let bands = segment_bands(pa, point(a, "out"), pb, point(b, "in"), offset, (depth_at(i), depth_at(i + 1)), dominant_sign, look);
                let straight = point(a, "out").is_none() && point(b, "in").is_none();
                let (oa, ob) = (depth_at(i), depth_at(i + 1));
                match (look.shade, bands.as_slice()) {
                    (Some(s), [(_, Some(false))]) if straight => shade_band(pa, pb, oa, ob, s, dominant_sign, &outline.segs).unwrap_or(bands),
                    (Some(s), _) if !straight => bands
                        .into_iter()
                        .flat_map(|(sp, tone)| {
                            let shaded = (tone == Some(false))
                                .then(|| piece_cubics(&sp))
                                .flatten()
                                .and_then(|(q, back)| shade_curve(q, back, s, dominant_sign, &outline.edges));
                            shaded.unwrap_or_else(|| vec![(sp, tone)])
                        })
                        .collect(),
                    _ => bands,
                }
            }
        })
        .collect()
}

/// The front and back curves of a curved band built by [`band_between`].
fn piece_cubics(sp: &OutSubpath) -> Option<([P; 4], [P; 4])> {
    let (a, b, c, d) = (sp.anchors.first()?, sp.anchors.get(1)?, sp.anchors.get(2)?, sp.anchors.get(3)?);
    let p = |v: [f64; 2]| (v[0], v[1]);
    Some(([p(a.p), p(a.out.unwrap_or(a.p)), p(b.h_in.unwrap_or(b.p)), p(b.p)], [p(d.p), p(d.h_in.unwrap_or(d.p)), p(c.out.unwrap_or(c.p)), p(c.p)]))
}

/// Builds a closed subpath segment by segment.
struct PathBuilder(Vec<OutAnchor>);

impl PathBuilder {
    fn new(start: P) -> Self {
        Self(vec![out_anchor(start, None, None)])
    }
    fn line(&mut self, to: P) {
        self.0.push(out_anchor(to, None, None));
    }
    fn curve(&mut self, h1: P, h2: P, to: P) {
        if let Some(last) = self.0.last_mut() {
            last.out = Some([h1.0, h1.1]);
        }
        self.0.push(out_anchor(to, Some(h2), None));
    }
    fn close(mut self) -> OutSubpath {
        let same = |a: &OutAnchor, b: &OutAnchor| (a.p[0] - b.p[0]).abs() < 1e-9 && (a.p[1] - b.p[1]).abs() < 1e-9;
        // A straight segment of zero length adds nothing: the next segment starts where it did,
        // with its handle.
        self.0.dedup_by(|b, a| {
            let empty = a.out.is_none() && b.h_in.is_none() && same(a, b);
            if empty {
                a.out = b.out;
            }
            empty
        });
        // A last anchor on top of the first is the same point: the closing segment ends there.
        if self.0.len() > 1
            && let (Some(first), Some(last)) = (self.0.first(), self.0.last())
            && same(first, last)
        {
            let h_in = last.h_in;
            self.0.pop();
            if let Some(first) = self.0.first_mut() {
                first.h_in = h_in;
            }
        }
        OutSubpath { anchors: self.0, closed: true }
    }
}

/// One piece of a shade line, from where the piece before it ends (at `u` along the band's curve)
/// to `to`: a curve with its two handles, or straight. `back`: it runs along the back edge.
struct ShadeSpan {
    to: P,
    handles: Option<(P, P)>,
    back: bool,
    u: f64,
}

/// [`shade_band`] for a lit curved band, front curve `q`, back curve `back`. The shade's depth
/// comes from the letter's true curves (`edges`: see [`first_hit_curved`]). The shade line is cut
/// only where it has a corner: where it leaves the front edge, reaches the back edge, or jumps
/// (each found by bisection). Each piece between two corners is then one bezier, following the
/// wall's own curvature (see [`wall_tangent`]) and fitted to the line (see [`fit_cubic`]), cut
/// again only where one bezier is too far from it. So the shade a stem casts down the wall of a
/// bowl is one bezier between two points: one on the front edge, one on the back edge. Any part
/// of the curve turned away from the light starts in shade at the front edge.
pub(crate) fn shade_curve(q: [P; 4], back: [P; 4], shadow: P, sign: f64, edges: &[[P; 4]]) -> Option<Vec<(OutSubpath, Option<bool>)>> {
    // How many points of the curve are tried for a corner of the shade line, and of a piece of the
    // line for fitting its bezier.
    const N: usize = 12;
    const K: usize = 8;
    const EPS: f64 = 1e-6;
    // A bezier is close enough within this much of the band's depth.
    const TOLERANCE: f64 = 0.01;
    let to_light = (-shadow.0, -shadow.1);
    if to_light.0.hypot(to_light.1) < 1e-9 {
        return None;
    }
    // Only the edges the band's rays can reach within one shadow length matter.
    let bounds = |pts: &[P]| {
        pts.iter().fold(((f64::MAX, f64::MAX), (f64::MIN, f64::MIN)), |(lo, hi), p| ((lo.0.min(p.0), lo.1.min(p.1)), (hi.0.max(p.0), hi.1.max(p.1))))
    };
    let (lo, hi) = bounds(&[q[0], q[1], q[2], q[3], add(q[0], to_light), add(q[1], to_light), add(q[2], to_light), add(q[3], to_light)]);
    let near: Vec<[P; 4]> = edges
        .iter()
        .copied()
        .filter(|e| {
            let (e_lo, e_hi) = bounds(e);
            e_hi.0 >= lo.0 && e_lo.0 <= hi.0 && e_hi.1 >= lo.1 && e_lo.1 <= hi.1
        })
        .collect();
    let depth = |u: f64| {
        let u = u.clamp(EPS, 1.0 - EPS);
        let outward = outward_vec(cubic_tangent(q[0], q[1], q[2], q[3], u), sign);
        if outward.0 * to_light.0 + outward.1 * to_light.1 <= 0.0 {
            return 0.0;
        }
        first_hit_curved(cubic_point(q, u), to_light, &near, sign).min(1.0)
    };
    // 0 on the front edge, 1 down the wall, 2 on the back edge.
    let zone = |t: f64| u8::from(t > 0.0) + u8::from(t >= 1.0);
    let samples: Vec<(f64, f64)> = (0..=N).map(|i| i as f64 / N as f64).map(|u| (u, depth(u))).collect();
    if samples.iter().all(|&(_, t)| t >= 1.0) {
        return None;
    }
    // An end of the band a hair from the front or the back edge is on it: no sliver there.
    let end = |&(u, t): &(f64, f64)| {
        (
            u,
            if t < 1e-4 {
                0.0
            } else if t > 1.0 - 1e-4 {
                1.0
            } else {
                t
            },
            false,
        )
    };
    // The corners of the shade line (u, t, whether it jumps there from the corner before).
    let mut knots: Vec<(f64, f64, bool)> = samples.first().map(end).into_iter().collect();
    for pair in samples.windows(2) {
        let [(mut a, mut ta), (b, tb)] = [pair[0], pair[1]];
        for _ in 0..3 {
            let crossing = zone(ta) != zone(tb);
            if !crossing && (ta - tb).abs() <= 0.25 {
                break;
            }
            let (mut l, mut h) = (a, b);
            for _ in 0..16 {
                let m = (l + h) / 2.0;
                let tm = depth(m);
                let same = if crossing { zone(tm) == zone(ta) } else { (tm - ta).abs() < (tm - tb).abs() };
                if same { l = m } else { h = m }
            }
            let (tl, th) = (depth(l), depth(h));
            if (tl - th).abs() > 0.05 {
                knots.push((l, tl, false));
                knots.push((h, th, true));
            } else if crossing {
                // It leaves the front edge or reaches the back edge smoothly.
                let edge = if zone(ta) == 0 || zone(th) == 0 { 0.0 } else { 1.0 };
                knots.push(((l + h) / 2.0, edge, false));
            } else {
                // Steep, but in one piece.
                break;
            }
            (a, ta) = (h, th);
        }
    }
    knots.extend(samples.last().map(end));

    let on_wall = |u: f64, t: f64| lerp(cubic_point(q, u), cubic_point(back, u), t);
    let unit = |v: P| {
        let len = v.0.hypot(v.1);
        (len > 1e-12).then(|| (v.0 / len, v.1 / len))
    };
    let deep = |u: f64| {
        let (f, b) = (cubic_point(q, u), cubic_point(back, u));
        (b.0 - f.0).hypot(b.1 - f.1)
    };
    let tolerance = TOLERANCE * deep(0.0).max(deep(0.5)).max(deep(1.0));
    let mut spans: Vec<ShadeSpan> = vec![];
    for pair in knots.windows(2) {
        let [(u0, t0, _), (u1, t1, jump)] = [pair[0], pair[1]];
        if jump {
            spans.push(ShadeSpan { to: on_wall(u1, t1), handles: None, back: t0 >= 1.0 && t1 >= 1.0, u: u1 });
            continue;
        }
        if u1 - u0 < 1e-9 {
            continue;
        }
        // Between two corners the line stays on the front edge, on the back edge (each the exact
        // curve), or down the wall.
        let within = zone(depth((u0 + u1) / 2.0));
        if within != 1 {
            let on = if within == 0 { q } else { back };
            let [_, h1, h2, to] = sub_cubic(on[0], on[1], on[2], on[3], u0, u1);
            spans.push(ShadeSpan { to, handles: Some((h1, h2)), back: within == 2, u: u1 });
            continue;
        }
        // One bezier through it, cut where it is farthest from the line while it is too far.
        let mut todo = vec![(u0, t0, u1, t1, 0)];
        while let Some((ua, ta, ub, tb, cuts)) = todo.pop() {
            let step = (ub - ua) / K as f64;
            let ts: Vec<f64> = (0..=K)
                .map(|j| match j {
                    0 => ta,
                    K => tb,
                    _ => depth(ua + step * j as f64),
                })
                .collect();
            let pts: Vec<P> = ts.iter().enumerate().map(|(j, &t)| on_wall(ua + step * j as f64, t)).collect();
            let (Some(&start), Some(&end)) = (pts.first(), pts.last()) else { continue };
            // How fast the shade deepens at each end, from the three points nearest to it.
            let rate = |a: f64, b: f64, c: f64| (-3.0 * a + 4.0 * b - c) / (2.0 * step);
            let (rate_a, rate_b) = (rate(ts[0], ts[1], ts[2]), -rate(ts[K], ts[K - 1], ts[K - 2]));
            let chord = unit((end.0 - start.0, end.1 - start.1)).unwrap_or((1.0, 0.0));
            let leave = unit(wall_tangent(q, back, ua, ta, rate_a)).unwrap_or(chord);
            let arrive = unit(wall_tangent(q, back, ub, tb, rate_b)).map_or((-chord.0, -chord.1), |v| (-v.0, -v.1));
            let (fit, err, worst) = fit_cubic(&pts, leave, arrive);
            if err > tolerance && cuts < 3 {
                let j = worst.clamp(1, K - 1);
                let (um, tm) = (ua + step * j as f64, ts[j]);
                todo.push((um, tm, ub, tb, cuts + 1));
                todo.push((ua, ta, um, tm, cuts + 1));
                continue;
            }
            spans.push(ShadeSpan { to: fit[3], handles: Some((fit[1], fit[2])), back: false, u: ub });
        }
    }

    // Where each span starts: the end of the one before it, or the start of the line.
    let first = knots.first().map_or((0.0, q[0]), |&(u, t, _)| (u, on_wall(u, t)));
    let from = |i: usize| i.checked_sub(1).and_then(|p| spans.get(p)).map_or(first, |s| (s.u, s.to));
    // Lit part: the exact front curve, then the shade line back from its end to its start.
    let mut lit = PathBuilder::new(q[0]);
    lit.curve(q[1], q[2], q[3]);
    lit.line(from(spans.len()).1);
    for (i, span) in spans.iter().enumerate().rev() {
        match span.handles {
            Some((h1, h2)) => lit.curve(h2, h1, from(i).1),
            None => lit.line(from(i).1),
        }
    }
    // Nothing is lit where the whole line is on the front edge.
    let mut result: Vec<(OutSubpath, Option<bool>)> =
        knots.iter().any(|&(_, t, _)| t > 0.0).then(|| (lit.close(), Some(false))).into_iter().collect();

    // Each run of the line above the back edge is one shaded piece, closed along the exact back
    // curve.
    let mut i = 0;
    while i < spans.len() {
        let run = spans[i..].iter().take_while(|s| !s.back).count();
        if run == 0 {
            i += 1;
            continue;
        }
        let ((ua, start), ub) = (from(i), spans[i + run - 1].u);
        let mut dark = PathBuilder::new(start);
        for span in &spans[i..i + run] {
            match span.handles {
                Some((h1, h2)) => dark.curve(h1, h2, span.to),
                None => dark.line(span.to),
            }
        }
        dark.line(cubic_point(back, ub));
        if ub > ua {
            let [to, c1, c2, _] = sub_cubic(back[0], back[1], back[2], back[3], ua, ub);
            dark.curve(c2, c1, to);
        }
        result.push((dark.close(), Some(true)));
        i += run;
    }
    Some(result)
}

/// The letter's front outline, for casting shade across it: its edges as beziers, a straight one
/// with its handles a third of the way along (for the shade on a curved wall, exact: see
/// [`shade_curve`]), and as straight segments, the curves flattened, each with its outward normal
/// (for the shade on a straight wall: see [`shade_band`]).
#[derive(Default)]
pub(crate) struct Outline {
    pub(crate) edges: Vec<[P; 4]>,
    pub(crate) segs: Vec<Seg>,
}

impl Outline {
    pub(crate) fn new(subpaths: &[Value], sign: f64) -> Self {
        const STEPS: usize = 8;
        let mut outline = Self::default();
        let push = |segs: &mut Vec<Seg>, a: P, b: P| {
            if a != b {
                segs.push((a, b, outward_vec((b.0 - a.0, b.1 - a.1), sign)));
            }
        };
        for sp in subpaths {
            let Some(anchors) = sp.get("anchors").and_then(Value::as_array) else { continue };
            let closed = sp.get("closed").and_then(Value::as_bool).unwrap_or(false);
            let n = anchors.len();
            let segments = if closed { n } else { n.saturating_sub(1) };
            for i in 0..segments {
                let (Some(a), Some(b)) = (anchors.get(i), anchors.get((i + 1) % n)) else { continue };
                let (Some(pa), Some(pb)) = (point(a, "p"), point(b, "p")) else { continue };
                let (h1, h2) = (point(a, "out"), point(b, "in"));
                if h1.is_none() && h2.is_none() {
                    if pa != pb {
                        outline.edges.push([pa, lerp(pa, pb, 1.0 / 3.0), lerp(pa, pb, 2.0 / 3.0), pb]);
                    }
                    push(&mut outline.segs, pa, pb);
                    continue;
                }
                let (p1, p2) = (h1.unwrap_or(pa), h2.unwrap_or(pb));
                outline.edges.push([pa, p1, p2, pb]);
                let mut prev = pa;
                for k in 1..=STEPS {
                    let q = split_cubic(pa, p1, p2, pb, k as f64 / STEPS as f64).0[3];
                    push(&mut outline.segs, prev, q);
                    prev = q;
                }
            }
        }
        outline
    }
}

/// An outline segment: its two ends and its outward normal.
pub(crate) type Seg = (P, P, P);

/// How far (in multiples of `dir`) the ray from `q` along `dir` goes before it enters the letter
/// through `outline`, ignoring the edge `own` it starts on; infinite when it never does. Crossings
/// on the way out don't count: a ray from a curve can graze the flattened outline next to its start.
fn first_hit(q: P, dir: P, outline: &[Seg], own: Option<(P, P)>) -> f64 {
    let mut best = f64::INFINITY;
    for &(y0, y1, n) in outline {
        if own.is_some_and(|o| o == (y0, y1) || o == (y1, y0)) || dir.0 * n.0 + dir.1 * n.1 >= 0.0 {
            continue;
        }
        let s = (y1.0 - y0.0, y1.1 - y0.1);
        let den = cross(dir, s);
        if den.abs() < 1e-12 {
            continue;
        }
        let r = (y0.0 - q.0, y0.1 - q.1);
        let (k, u) = (cross(r, s) / den, cross(r, dir) / den);
        if k >= 0.0 && (-1e-9..=1.0 + 1e-9).contains(&u) && k < best {
            best = k;
        }
    }
    best
}

/// [`first_hit`] against the letter's true curves (`edges`: see [`Outline`]): how far (in
/// multiples of `dir`) the ray from `from` along `dir` goes before it enters the letter, infinite
/// when it doesn't within one `dir`. Exact, so a ray grazing the hollow curve it starts on meets
/// it again where it really does, and one starting on a curve doesn't count that start as a hit.
fn first_hit_curved(from: P, dir: P, edges: &[[P; 4]], sign: f64) -> f64 {
    let dd = dir.0 * dir.0 + dir.1 * dir.1;
    let mut best = f64::INFINITY;
    for e in edges {
        // Each control point's side of the ray, and how far along it: the curve's own are the
        // same blend of them as its points are of the control points.
        let rel = e.map(|p| (p.0 - from.0, p.1 - from.1));
        let side = rel.map(|r| cross(r, dir));
        let along = rel.map(|r| (r.0 * dir.0 + r.1 * dir.1) / dd);
        // A curve stays within its control points: all on one side of the ray, behind its start,
        // or past what's already found (or one `dir`), it can't be the first hit.
        let limit = best.min(1.0);
        if side.iter().all(|&s| s > 0.0) || side.iter().all(|&s| s < 0.0) || along.iter().all(|&k| k < 0.0) || along.iter().all(|&k| k > limit) {
            continue;
        }
        let [s0, s1, s2, s3] = side;
        for s in cubic_roots(s3 - 3.0 * s2 + 3.0 * s1 - s0, 3.0 * (s2 - 2.0 * s1 + s0), 3.0 * (s1 - s0), s0).into_iter().flatten() {
            if !(-1e-9..=1.0 + 1e-9).contains(&s) {
                continue;
            }
            let s = s.clamp(0.0, 1.0);
            let mt = 1.0 - s;
            let k = mt * mt * mt * along[0] + 3.0 * mt * mt * s * along[1] + 3.0 * mt * s * s * along[2] + s * s * s * along[3];
            let n = outward_vec(cubic_tangent(e[0], e[1], e[2], e[3], s), sign);
            if k > 1e-9 && k < best && dir.0 * n.0 + dir.1 * n.1 < 0.0 {
                best = k;
            }
        }
    }
    best
}

/// The lit band of straight edge `v` → `w`, split into its lit part and the parts the rest of the
/// letter shades. The letter is a slab: its front face on top, its back face on the ground, the
/// shadow `shadow` further along. A point of the band at `t` of the way down (0 on the front edge,
/// 1 on the back edge) is in shade when the ray from it towards the light (`-shadow` per unit of
/// height, seen from above) meets the letter within that height: for each point of the front edge,
/// the shade starts at the depth where its ray first meets `outline` (a bar, a diagonal, the far
/// side of a counter...) and runs down to the back edge. That depth is piecewise linear along the
/// edge, breaking only where a ray passes through a corner of the outline, so the shade line is
/// exact. `oa`/`ob`: how deep the band goes at `v`/`w` (see [`depth_offsets`]). `None` when
/// nothing shades the band (or it faces away from the light: it is then in its own shade already).
pub(crate) fn shade_band(v: P, w: P, oa: P, ob: P, shadow: P, sign: f64, outline: &[Seg]) -> Option<Vec<(OutSubpath, Option<bool>)>> {
    const EPS: f64 = 1e-6;
    let e = (w.0 - v.0, w.1 - v.1);
    let to_light = (-shadow.0, -shadow.1);
    let outward = compass_offset(outward_bearing(e, sign), 1.0);
    let det = cross(e, to_light);
    if outward.0 * to_light.0 + outward.1 * to_light.1 <= 1e-9 || det.abs() < 1e-12 {
        return None;
    }
    // Only the edges the band's rays can reach within one shadow length matter.
    let (lo, hi) = [v, w, add(v, to_light), add(w, to_light)]
        .iter()
        .fold(((f64::MAX, f64::MAX), (f64::MIN, f64::MIN)), |(lo, hi), p| ((lo.0.min(p.0), lo.1.min(p.1)), (hi.0.max(p.0), hi.1.max(p.1))));
    let near: Vec<Seg> = outline
        .iter()
        .copied()
        .filter(|(a, b, _)| a.0.max(b.0) >= lo.0 && a.0.min(b.0) <= hi.0 && a.1.max(b.1) >= lo.1 && a.1.min(b.1) <= hi.1)
        .collect();
    let depth = |alpha: f64| first_hit((v.0 + e.0 * alpha, v.1 + e.1 * alpha), to_light, &near, Some((v, w))).min(1.0);
    // Where a ray passes through a corner of the outline, the shade line may break or jump.
    let mut cuts: Vec<f64> = near
        .iter()
        .flat_map(|&(a, b, _)| [a, b])
        .filter_map(|x| {
            let r = (x.0 - v.0, x.1 - v.1);
            let (alpha, k) = (cross(r, to_light) / det, cross(e, r) / det);
            (alpha > EPS && alpha < 1.0 - EPS && (0.0..=1.0).contains(&k)).then_some(alpha)
        })
        .collect();
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < EPS);
    let mut samples = vec![(0.0, depth(EPS))];
    for c in cuts {
        samples.push((c, depth(c - EPS)));
        samples.push((c, depth(c + EPS)));
    }
    samples.push((1.0, depth(1.0 - EPS)));
    if samples.iter().all(|&(_, t)| t >= 1.0) {
        return None;
    }
    // Add the points where the shade line reaches the back edge between two samples.
    let mut pts: Vec<(f64, f64)> = vec![];
    for pair in samples.windows(2) {
        let [(a, ta), (b, tb)] = [pair[0], pair[1]];
        pts.push((a, ta));
        if b - a > 2.0 * EPS && (ta < 1.0) != (tb < 1.0) {
            let (mut l, mut h) = (a + EPS, b - EPS);
            for _ in 0..30 {
                let m = (l + h) / 2.0;
                if (depth(m) < 1.0) == (ta < 1.0) { l = m } else { h = m }
            }
            pts.push(((l + h) / 2.0, 1.0));
        }
    }
    pts.extend(samples.last().copied());

    let at = |(alpha, t): (f64, f64)| {
        let o = (oa.0 + (ob.0 - oa.0) * alpha, oa.1 + (ob.1 - oa.1) * alpha);
        (v.0 + e.0 * alpha + o.0 * t, v.1 + e.1 * alpha + o.1 * t)
    };
    let poly = |pts: Vec<(f64, f64)>| {
        let mut ps: Vec<P> = pts.into_iter().map(at).collect();
        ps.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
        OutSubpath { anchors: ps.into_iter().map(|p| out_anchor(p, None, None)).collect(), closed: true }
    };
    let mut lit = vec![(0.0, 0.0), (1.0, 0.0)];
    lit.extend(pts.iter().rev());
    let mut result = vec![(poly(lit), Some(false))];
    // Each run of the front edge whose shade starts above the back edge is one shaded piece.
    let mut run: Vec<(f64, f64)> = vec![];
    for (i, &p) in pts.iter().enumerate() {
        let inside = p.1 < 1.0 || pts.get(i + 1).is_some_and(|q| q.1 < 1.0) || (i > 0 && pts[i - 1].1 < 1.0);
        if inside {
            run.push(p);
        }
        if !inside || i + 1 == pts.len() {
            if run.len() >= 2 {
                let (first, last) = (run[0], run[run.len() - 1]);
                if last.1 < 1.0 {
                    run.push((last.0, 1.0));
                }
                if first.1 < 1.0 {
                    run.push((first.0, 1.0));
                }
                result.push((poly(std::mem::take(&mut run)), Some(true)));
            }
            run.clear();
        }
    }
    Some(result)
}

/// A normal boundary edge, processed as usual, or a bridge replacing a run of dropped ones: see
/// [`bridge_runs`].
pub(crate) enum BandPiece {
    Edge(usize),
    Bridge(usize, usize),
}

/// Splits `segments` consecutive boundary edges into normal per-edge pieces and "bridges": a
/// bridge replaces a MAXIMAL RUN of 1+ consecutive edges `is_dropped` reports as fully hidden,
/// from the run's own first vertex straight to its last, forced to stay visible (never itself
/// dropped) — see [`bands_for_subpath`]'s doc comment for why. Vertex indices in a returned
/// `Bridge` may be `>= segments` (wrapping around a closed subpath): take them `% segments` (or
/// `% anchors.len()`) before indexing.
pub(crate) fn bridge_runs(segments: usize, closed: bool, is_dropped: impl Fn(usize) -> bool) -> Vec<BandPiece> {
    if segments == 0 {
        return vec![];
    }
    let dropped: Vec<bool> = (0..segments).map(&is_dropped).collect();
    if closed && dropped.iter().all(|&d| d) {
        return vec![];
    }
    // Start the scan at a kept edge for a closed subpath, so a run is never split by having to
    // wrap past the end of the list back to the start.
    let start = if closed { dropped.iter().position(|&d| !d).unwrap_or(0) } else { 0 };
    let mut pieces = Vec::new();
    let mut i = 0;
    while i < segments {
        let idx = (start + i) % segments;
        if !dropped[idx] {
            pieces.push(BandPiece::Edge(idx));
            i += 1;
            continue;
        }
        let run_start = idx;
        let mut len = 1;
        while len < segments && (closed || start + i + len < segments) && dropped[(start + i + len) % segments] {
            len += 1;
        }
        pieces.push(BandPiece::Bridge(run_start, run_start + len));
        i += len;
    }
    pieces
}

/// The band(s) between edge `a`(`a_out`) → `b`(`b_in`) and its copy offset by `offset`: pruned
/// entirely (an empty `Vec`) when every bit of it faces away from `angle` (see [`face_tone`]),
/// else tagged with which cavalier-perspective tone each kept piece belongs to (`true` for the
/// tone nearer `dark_reference`, `false` for the other; `None` when `face` is `None`, a single
/// uniform tone, nothing pruned). `sign` is the parent subpath's own winding sign, needed by
/// [`face_tone`] to find each piece's true outward direction. One straight-sided band for a
/// straight edge. For a curved one, one band per piece between [`tangent_crossings`] of the offset
/// direction — self-intersection avoidance AND the exact visibility boundary at once, since a
/// piece's outward direction is exactly 90° from `angle` precisely where its tangent is parallel
/// to `offset` — and, when two-tone, of the tone boundary (`d1+45°`, the midpoint between the two
/// visible faces) — the curve's true shape on both sides, not a polygon approximation of it, split
/// only where the sweep's own direction, tone or visibility actually changes. `ends`: how deep the
/// band goes at `a` and at `b` (the optical correction's back face; `(offset, offset)` without it).
pub(crate) fn segment_bands(
    a: P,
    a_out: Option<P>,
    b: P,
    b_in: Option<P>,
    offset: P,
    ends: (P, P),
    sign: f64,
    look: &Look,
) -> Vec<(OutSubpath, Option<bool>)> {
    let (oa, ob) = ends;
    if a_out.is_none() && b_in.is_none() {
        let Some(tone) = face_tone((b.0 - a.0, b.1 - a.1), sign, look) else { return vec![] };
        return vec![(band_skewed(a, b, oa, ob), tone)];
    }
    let (p1, p2) = (a_out.unwrap_or(a), b_in.unwrap_or(b));
    let mut ts = vec![0.0];
    ts.extend(tangent_crossings(a, p1, p2, b, offset));
    if look.face.is_some() {
        let unit = {
            let len = (offset.0 * offset.0 + offset.1 * offset.1).sqrt().max(1e-9);
            (offset.0 / len, offset.1 / len)
        };
        // The tone changes where the outward bearing crosses `look.split`, i.e. where the tangent
        // is perpendicular to it. Skip when that's the offset's own line: already covered above.
        let dir = compass_offset(look.split + 90.0, 1.0);
        if cross(dir, unit).abs() > 1e-9 {
            ts.extend(tangent_crossings(a, p1, p2, b, dir));
        }
    }
    ts.push(1.0);
    ts.sort_by(f64::total_cmp);
    ts.dedup_by(|x, y| (*x - *y).abs() < 1e-7);
    // The back curve: each end's handle moves with its own anchor, as on the back face.
    let back = [add(a, oa), add(p1, oa), add(p2, ob), add(b, ob)];
    ts.windows(2)
        .filter_map(|w| {
            let front = sub_cubic(a, p1, p2, b, w[0], w[1]);
            let back = sub_cubic(back[0], back[1], back[2], back[3], w[0], w[1]);
            let tone = face_tone(cubic_tangent(a, p1, p2, b, (w[0] + w[1]) / 2.0), sign, look)?;
            Some((band_between(front, back), tone))
        })
        .collect()
}
