//! Close Shade: a VectorCraft plug-in (plug-in ABI v1, see `docs/plugins.md`), built from this one
//! source as two modules, since a manifest has one `kind`:
//!
//! - the **object filter** (the default build, the released `letter-extrude.wasm`): every back
//!   face and side band is a plain, separate output object, so each one is independently
//!   selectable, recolourable or deletable after the filter runs. It is an ordinary filter with
//!   the usual instruction budget, because VectorCraft gives a `budget: "heavy"` filter's dialog
//!   no Preview, and the shade is set by eye. It asks for no permission and imports nothing, so
//!   it installs without a prompt and loads from the Additional Plug-ins Folder;
//! - the **live effect** (the `effect` feature, experimental): the same faces returned as painted
//!   pieces (`paintOutput`, plug-in API level 2), which stay live in the Appearance panel until
//!   Object › Expand Appearance writes them as paths. It is run on one object at a time.
//!
//! Which of the two a run is comes from `_context.mode` in its parameters, so both modules share
//! all the geometry below.
//!
//! Reproduces the classic hand-lettering "fake perspective" extrusion: duplicate the letterform,
//! offset the copy backwards by an angle and a distance, and fill the gap between the two copies
//! with one quadrilateral (or curved band, following the original curve) per boundary edge. Unlike
//! the built-in Extrude & Bevel effect (a true 3D rotation, which also tilts the front face to
//! reveal depth), the front face here stays exactly where the art is: only a 2D offset simulates
//! depth, as in the manual duplicate-and-connect technique.
//!
//! The anchors of every back face and band are built as plain structs and serialized straight to
//! JSON bytes (never through a `serde_json::Value` tree): building each one as a `Value` (a
//! `String`-keyed map, allocated per field) costs enough interpreted instructions in the plug-in
//! sandbox to exceed its budget at any real scale. Only `serde` and `serde_json` are used: no
//! imports, no WASI.

mod faces;
mod geom;
mod output;
mod paint;
mod shadow;
#[cfg(test)]
mod tests;

use serde_json::Value;

use faces::*;
use geom::*;
use output::*;
use paint::*;
use shadow::*;

/// The parameters, which the filter and the live effect share. Whole numbers with a slider:
/// VectorCraft shows a `number` with three decimals, an `int` slider with none.
macro_rules! params {
    () => {
        r#"{
    "angle": {"type": "int", "min": 0, "max": 360, "default": 225, "widget": "slider"},
    "depth": {"type": "int", "min": 1, "max": 2000, "default": 40, "widget": "slider"},
    "shade": {"type": "int", "min": 0, "max": 100, "default": 55, "widget": "slider"},
    "shadeContrast": {"type": "int", "min": 0, "max": 100, "default": 30, "widget": "slider"},
    "opticalCorrection": {"type": "bool", "default": false},
    "opticalAmount": {"type": "int", "min": 0, "max": 100, "default": 0, "widget": "slider"},
    "dropShadow": {"type": "bool", "default": false},
    "dropShadowAngle": {"type": "int", "min": 0, "max": 360, "default": 115, "widget": "slider"},
    "dropShadowDistance": {"type": "int", "min": 1, "max": 2000, "default": 50, "widget": "slider"}
  }"#
    };
}

/// The object filter's manifest. Its `version` is the crate's. The description is kept to one
/// short sentence: VectorCraft's parameter dialog shows it above the fields, and in v0.25 a long
/// one appears to stretch the dialog, and with it the slider of every number.
#[cfg(any(test, not(feature = "effect")))]
const FILTER_MANIFEST: &str = concat!(
    r#"{
  "id": "lettering.extrude2d",
  "name": "Close Shade",
  "version": ""#,
    env!("CARGO_PKG_VERSION"),
    r#"",
  "kind": "filter",
  "author": "VectorCraft contributors",
  "description": "Draws a sign painter's close shade on the selected letterforms.",
  "params": "#,
    params!(),
    "\n}"
);

/// The live effect's manifest. `paintOutput` (live effects at `api` 2 only) lets it return
/// painted pieces instead of geometry alone. It lists no `permissions`: it imports nothing from
/// the host, so the ones its kind implies (`doc.read`, `effect.render`) are all it needs. It has
/// an id of its own, since installing a module replaces the one with the same id.
#[cfg(any(test, feature = "effect"))]
const EFFECT_MANIFEST: &str = concat!(
    r#"{
  "id": "lettering.extrude2d.live",
  "name": "Close Shade Live",
  "version": ""#,
    env!("CARGO_PKG_VERSION"),
    r#"",
  "kind": "effect",
  "api": 2,
  "paintOutput": true,
  "author": "VectorCraft contributors",
  "description": "Draws a sign painter's close shade on the object, as a live effect.",
  "params": "#,
    params!(),
    "\n}"
);

#[cfg(not(feature = "effect"))]
const MANIFEST: &str = FILTER_MANIFEST;
#[cfg(feature = "effect")]
const MANIFEST: &str = EFFECT_MANIFEST;

#[unsafe(no_mangle)]
pub extern "C" fn vc_abi_version() -> u32 {
    1
}

/// `len << 32 | ptr` of the UTF-8 manifest JSON.
#[unsafe(no_mangle)]
pub extern "C" fn vc_manifest() -> u64 {
    pack(MANIFEST.as_bytes())
}

/// A block of `size` bytes the host writes the input and the parameters into. Never freed: every
/// run gets a fresh instance.
#[unsafe(no_mangle)]
pub extern "C" fn vc_alloc(size: u32) -> u32 {
    let mut block = Vec::<u8>::with_capacity(size as usize);
    let ptr = block.as_mut_ptr();
    std::mem::forget(block);
    ptr as u32
}

/// Runs the filter: `input` holds `{"objects": [...]}`, `params` the parameters. Returns the
/// output JSON as `len << 32 | ptr`, or a negative error code.
///
/// # Safety
/// The host guarantees both blocks came from `vc_alloc` and hold `*_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vc_run(input: *const u8, input_len: u32, params: *const u8, params_len: u32) -> i64 {
    // SAFETY: see the function's contract.
    let (input, params) = unsafe { (std::slice::from_raw_parts(input, input_len as usize), std::slice::from_raw_parts(params, params_len as usize)) };
    let (Ok(doc), Ok(params)) = (serde_json::from_slice::<Value>(input), serde_json::from_slice::<Value>(params)) else { return -1 };
    let bytes = run(&doc, &params).leak();
    pack(bytes) as i64
}

const NO_SELECTION: &[u8] = br#"{"error":"Select one or more letterforms (paths or compound paths) to shade."}"#;
/// A live effect on a stroke may return only `strokes`, and every face of a shade is a fill.
const ON_A_STROKE: &[u8] = br#"{"error":"Close Shade paints filled faces: apply it to the object or to one of its fills, not to a stroke."}"#;

/// Where a live effect's run sits in the object's appearance (`_context.item`), which says what
/// its pieces may paint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// One of the object's effects: a piece may give fills and strokes.
    Object,
    /// One of the own effects of this fill, counted from the bottom: a piece may give only fills.
    Fill(usize),
    /// One of a stroke's own effects: a piece may give only strokes.
    Stroke,
}

/// The [`Target`] of a live effect's run, `None` for an object filter's (`_context.mode`).
fn effect_target(params: &Value) -> Option<Target> {
    let context = &params["_context"];
    if context["mode"].as_str() != Some("effect") {
        return None;
    }
    let item = &context["item"];
    Some(match item["fill"].as_u64() {
        Some(i) => Target::Fill(usize::try_from(i).unwrap_or(usize::MAX)),
        None if item.get("stroke").is_some() => Target::Stroke,
        None => Target::Object,
    })
}

/// The paint the faces of `obj` are shaded from: the fill a live effect sits on, when it sits on
/// one that paints, else what [`top_paint`] gives (always so for an object filter).
pub(crate) fn base_paint(obj: &Value, target: Option<Target>) -> Value {
    if let Some(Target::Fill(i)) = target
        && let Some(paint) = obj["fills"].get(i).filter(|p| !p.is_null())
    {
        return paint.clone();
    }
    top_paint(obj)
}

/// The plug-in's own logic, independent of the WASM boundary so it can be unit-tested natively:
/// an object filter's objects, or for a live effect its painted pieces, in the same order and
/// with the same geometry. Returns the output JSON bytes directly (never an intermediate `Value`
/// tree): see the module doc comment.
fn run(doc: &Value, params: &Value) -> Vec<u8> {
    let target = effect_target(params);
    if target == Some(Target::Stroke) {
        return ON_A_STROKE.to_vec();
    }
    let objects = doc["objects"].as_array().cloned().unwrap_or_default();
    if objects.is_empty() {
        return NO_SELECTION.to_vec();
    }
    let angle = params["angle"].as_f64().unwrap_or(225.0);
    let distance = params["depth"].as_f64().unwrap_or(40.0).clamp(1.0, 2000.0);
    let contrast = (params["shadeContrast"].as_f64().unwrap_or(30.0) / 100.0).clamp(0.0, 1.0);
    let side_amt = (params["shade"].as_f64().unwrap_or(55.0) / 100.0).clamp(0.0, 1.0);
    let offset = compass_offset(angle, distance);
    let shadow_on = params["dropShadow"].as_bool().unwrap_or(false);
    let valid: Vec<&Value> = objects.iter().filter(|o| o.get("path").is_some()).collect();

    // The cast shadow (one merged shape, every letter's outer silhouette — never its counters —
    // extruded again towards the shadow's own angle and distance) goes first: under the depth and
    // the front faces, at the very back of the whole selection.
    let mut result = vec![];
    let shadow_angle = params["dropShadowAngle"].as_f64().unwrap_or(115.0);
    let shadow_distance = params["dropShadowDistance"].as_f64().unwrap_or(50.0).clamp(1.0, 2000.0);
    let optical = if params["opticalCorrection"].as_bool().unwrap_or(false) { params["opticalAmount"].as_f64().unwrap_or(0.0) / 100.0 } else { 0.0 };
    let look = Look::new(angle, shadow_on.then_some((shadow_angle, shadow_distance))).with_optical(optical);
    if shadow_on {
        result.extend(shadow_object(&valid, offset, compass_offset(shadow_angle, shadow_distance), side_amt, &look));
    }

    // Every letter's depth (back face + side bands) is stacked below every letter's front face:
    // with several letters (e.g. a word typed left to right), one letter's depth must never cover
    // a neighbour's front face. Within that, each letter's own back stays behind its own bands,
    // which are sorted by how far along the offset direction they sit: a band positioned further
    // IN that direction (e.g. towards the bottom-left at 225°) is physically nearer the viewer in
    // this fake-perspective technique, hence drawn LAST (on top) of one further against it (e.g.
    // towards the top-right there), not the other way around — this is what keeps overlapping
    // bands at a concave corner (e.g. where a letter's leg meets its stem) layering in the right
    // order, exactly like the back face vs. the front face already do (back is 100% against the
    // offset direction, front is 100% towards the viewer, and every band sits somewhere on that
    // same single depth axis in between). The LETTERS themselves are bucketed in an order that
    // depends on which way the offset leans horizontally: an eastward-leaning extrusion (its own
    // distance pushed rightward, `offset.0 >= 0`) pushes each letter's depth into the NEXT
    // letter's space, so the natural typing order already puts an earlier letter's depth behind a
    // later one, as wanted. A westward-leaning one (`offset.0 < 0`) pushes depth the other way,
    // into the PREVIOUS letter's space instead — reaching backwards over text already laid down —
    // so that encroaching depth must stay behind the earlier letter it reaches into, meaning the
    // bucket order has to run the other way: the LAST letter's depth is the most hidden, the
    // FIRST letter's the least.
    // The cast shadow stands in for the scene's own light direction (the light sits opposite the
    // shadow, so the pair of visible faces nearest the shadow's OWN direction are the ones turned
    // away from the light), else South stays dark (an overhead light, as in ordinary lettering);
    // with a shadow, concave corners also cast a shade line on the faces next to them. See
    // [`face_tone`] and [`Look`].
    let mut per_letter: Vec<(Option<OutItem>, Vec<(f64, OutItem)>, Option<OutItem>)> =
        valid.iter().map(|obj| extrude_one(obj, &base_paint(obj, target), offset, side_amt, contrast, &look)).collect();
    let fronts: Vec<OutItem> = per_letter.iter_mut().filter_map(|(_, _, front)| front.take()).collect();
    if offset.0 < 0.0 {
        per_letter.reverse();
    }
    let (mut backs, mut bands) = (vec![], vec![]);
    for (back, mut letter_bands, _) in per_letter {
        backs.extend(back);
        letter_bands.sort_by(|a, b| a.0.total_cmp(&b.0));
        bands.extend(letter_bands.into_iter().map(|(_, item)| item));
    }
    if result.is_empty() && backs.is_empty() && bands.is_empty() && fronts.is_empty() {
        return NO_SELECTION.to_vec();
    }
    result.extend(backs);
    result.extend(bands);
    result.extend(fronts);
    if let Some(target) = target {
        result = painted_pieces(result, &valid, target);
    }
    serde_json::to_vec(&Output { objects: result }).unwrap_or_else(|_| NO_SELECTION.to_vec())
}

/// A live effect's result from an object filter's: each new object becomes a piece with its own
/// fill (the cast shadow, the back faces, the bands, in the same order), and the front faces,
/// which a filter keeps by `id`, become each object's own geometry painted as the object is,
/// drawn last so that they stay on top. An effect is given no `id`, and its pieces are checked
/// with nothing clamped or unlinked for it, hence [`unlinked`].
fn painted_pieces(items: Vec<OutItem>, objects: &[&Value], target: Target) -> Vec<OutItem> {
    let strokes = (target == Target::Object).then_some([]);
    let faces = items.into_iter().filter_map(|item| match item {
        OutItem::New(NewObj { path, fill_rule, fills: [fill], .. }) => {
            Some(OutItem::Face { path, fill_rule, fills: [unlinked(fill)], strokes: strokes.clone() })
        }
        _ => None,
    });
    let fronts = objects.iter().filter_map(|obj| obj.get("path")).map(|path| OutItem::Front { path: path.clone() });
    faces.chain(fronts).collect()
}

fn pack(bytes: &[u8]) -> u64 {
    ((bytes.len() as u64) << 32) | bytes.as_ptr() as u64
}
