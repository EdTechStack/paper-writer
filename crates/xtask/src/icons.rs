//! `cargo xtask icons` (Issue 6c): the six `@_` artworks of the Paper page "Icon" → every icon file.
//!
//! The only hand-made source is `crates/app/icons/src/glyph.svg` (the outlined `@` and the cursor on
//! the macOS 1024 grid). Colours, shadows and the macOS 26 glass rim come from the Paper JSX and live in
//! [`ARTWORKS`]. Outputs (all committed, rerunning gives no diff):
//! - `crates/app/icons/{icon.icns,icon.png,32x32.png,128x128.png,128x128@2x.png}`: bundle icon (White),
//!   the fallback on macOS 14/15;
//! - `crates/app/icons/AppIcon.icon/`: Icon Composer document (White + Dark appearance; macOS 26 builds
//!   Clear and Tinted from its layers). The bundler compiles it into `Assets.car`;
//! - `crates/app/icons/variants/<id>.png` (512 px): the Dock/⌘-Tab image for a fixed choice;
//! - `ui/public/brand/app-icon-<id>.svg`: the app's own marks;
//! - `crates/app/icons/dmg-background.png` + `@2x`: the 14A DMG background (600×400);
//! - `crates/app/icons/hicolor/<size>x<size>/apps/paper-writer.png` (16–512)
//!   and `hicolor/scalable/apps/paper-writer.svg`: the Linux icon theme;
//! - `extension/icons/icon<size>.png`: the browser extension.

use anyhow::{Context, Result, bail};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use tw_core::product;

/// Tile on the 1024 grid (Paper "Tile": 824×824 at 100,100, radius 185).
const TILE: Rect = Rect { x: 100.0, y: 100.0, w: 824.0, h: 824.0, r: 185.0 };
/// Text box of the `@` (Paper: top 169.5, line-height 379.1); its fill gradient spans this box.
const GLYPH_BOX_Y: (f64, f64) = (169.5, 169.5 + 379.1);
/// Variant PNG size: enough for the largest Dock tile (128 pt @2x) with room to spare.
const VARIANT_PX: u32 = 512;

struct Artwork {
    id: &'static str,
    tile: [&'static str; 2],
    glyph: [&'static str; 2],
    /// Paper's cursor gradient starts far above the box (`-969.95%`), so it is nearly the end colour.
    cursor_from: f64,
    /// 1 px `-webkit-text-stroke` on the `@` and `outline` around the cursor.
    edge: Option<&'static str>,
    rim: &'static [Shadow],
}

/// Paper page "Icon", artboards "App Icon <Name>" (2026-12-09).
const ARTWORKS: [Artwork; 6] = [
    Artwork {
        id: "white",
        tile: ["#FFFFFF", "#EBEBEB"],
        glyph: ["#4D4D4D", "#000000"],
        cursor_from: -9.6995,
        edge: Some("#DDDDDD"),
        rim: RIM_LIGHT,
    },
    Artwork {
        id: "dark",
        tile: ["#2E2E32", "#161616"],
        glyph: ["#FFFFFF", "#C7C7C7"],
        cursor_from: -10.6064,
        edge: None,
        rim: RIM,
    },
    Artwork {
        id: "ink",
        tile: ["#2F68E7", "#2050BB"],
        glyph: ["#FFFFFF", "#C7C7C7"],
        cursor_from: -9.6995,
        edge: None,
        rim: RIM,
    },
    Artwork {
        id: "hyperlink",
        tile: ["#009CFF", "#007BFF"],
        glyph: ["#FFFFFF", "#C7C7C7"],
        cursor_from: -9.6995,
        edge: None,
        rim: RIM,
    },
    Artwork {
        id: "graphite",
        tile: ["#A0A0A3", "#7F7F84"],
        glyph: ["#FFFFFF", "#C7C7C7"],
        cursor_from: -9.6995,
        edge: None,
        rim: RIM,
    },
    Artwork {
        id: "vellum",
        tile: ["#B4AC9B", "#DFDCCF"],
        glyph: ["#FFFFFF", "#E6E6E6"],
        cursor_from: -9.6995,
        edge: Some("#FFFFFF"),
        rim: RIM,
    },
];

/// `box-shadow` entry. Lists are in CSS order (first = on top).
#[derive(Clone, Copy)]
struct Shadow {
    dx: f64,
    dy: f64,
    blur: f64,
    spread: f64,
    color: &'static str,
    inset: bool,
}

const fn inset(dx: f64, dy: f64, blur: f64, spread: f64, color: &'static str) -> Shadow {
    Shadow { dx, dy, blur, spread, color, inset: true }
}

/// Paper "Tile" shadows (all six).
const TILE_SHADOWS: &[Shadow] = &[
    inset(0.0, 3.0, 2.0, 0.0, "#FFFFFFB3"),
    inset(0.0, -3.0, 2.0, 0.0, "#0000001F"),
    Shadow { dx: 0.0, dy: 10.0, blur: 22.0, spread: 0.0, color: "#00000047", inset: false },
];
/// Paper "Rim" layer: the macOS 26 glass edge (owner-approved 2026-12-09).
const RIM: &[Shadow] = &[
    inset(0.0, 0.0, 0.0, 1.0, "#00000026"),
    inset(9.0, 9.0, 4.0, -5.0, "#FFFFFFF2"),
    inset(-9.0, -9.0, 4.0, -5.0, "#FFFFFFB3"),
    inset(0.0, 0.0, 0.0, 4.0, "#FFFFFF38"),
];
/// The White tile's rim (a white highlight would vanish on it).
const RIM_LIGHT: &[Shadow] = &[
    inset(0.0, 0.0, 0.0, 1.0, "#00000033"),
    inset(9.0, 9.0, 4.0, -5.0, "#FFFFFFFF"),
    inset(-9.0, -9.0, 4.0, -5.0, "#0000001A"),
    inset(0.0, 0.0, 0.0, 4.0, "#00000012"),
];

#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
}

impl Rect {
    fn grow(self, by: f64) -> Rect {
        Rect { x: self.x - by, y: self.y - by, w: self.w + 2.0 * by, h: self.h + 2.0 * by, r: (self.r + by).max(0.0) }
    }
    fn shift(self, dx: f64, dy: f64) -> Rect {
        Rect { x: self.x + dx, y: self.y + dy, ..self }
    }
    fn path(self) -> String {
        let Rect { x, y, w, h, r } = self;
        let r = r.min(w / 2.0).min(h / 2.0);
        format!(
            "M{a} {y}H{b}A{r} {r} 0 0 1 {xe} {c}V{d}A{r} {r} 0 0 1 {b} {ye}H{a}A{r} {r} 0 0 1 {x} {d}V{c}A{r} {r} 0 0 1 {a} {y}Z",
            a = n(x + r),
            b = n(x + w - r),
            c = n(y + r),
            d = n(y + h - r),
            xe = n(x + w),
            ye = n(y + h),
            x = n(x),
            y = n(y),
            r = n(r),
        )
    }
}

/// Number formatting that is stable across runs (no `-0`, max 3 decimals).
fn n(v: f64) -> String {
    let s = format!("{:.3}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s == "-0" { "0".into() } else { s }
}

/// The hand-made shapes from `glyph.svg`.
struct Glyph {
    at: String,
    cursor: Rect,
}

fn attr<'a>(tag: &'a str, name: &str) -> Result<&'a str> {
    let key = format!(" {name}=\"");
    let start = tag.find(&key).with_context(|| format!("glyph.svg: missing {name}"))? + key.len();
    let len = tag[start..].find('"').context("glyph.svg: unterminated attribute")?;
    Ok(&tag[start..start + len])
}

fn element<'a>(svg: &'a str, id: &str) -> Result<&'a str> {
    let start = svg.find(&format!("id=\"{id}\"")).with_context(|| format!("glyph.svg: no #{id}"))?;
    let start = svg[..start].rfind('<').context("glyph.svg: malformed")?;
    let end = start + svg[start..].find('>').context("glyph.svg: malformed")?;
    Ok(&svg[start..end])
}

fn load_glyph(path: &Path) -> Result<Glyph> {
    let svg = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let at = attr(element(&svg, "at")?, "d")?.to_string();
    let c = element(&svg, "cursor")?;
    let num = |k: &str| -> Result<f64> { Ok(attr(c, k)?.parse()?) };
    let cursor = Rect { x: num("x")?, y: num("y")?, w: num("width")?, h: num("height")?, r: num("rx")? };
    Ok(Glyph { at, cursor })
}

// ---------- colour: Paper interpolates gradients in oklab; SVG can't, so we add stops ----------

fn hex(c: &str) -> Result<[f64; 4]> {
    let h = c.trim_start_matches('#');
    let byte = |i: usize| -> Result<f64> { Ok(u8::from_str_radix(&h[i..i + 2], 16)? as f64 / 255.0) };
    match h.len() {
        6 => Ok([byte(0)?, byte(2)?, byte(4)?, 1.0]),
        8 => Ok([byte(0)?, byte(2)?, byte(4)?, byte(6)?]),
        _ => bail!("bad colour {c}"),
    }
}

fn to_oklab([r, g, b, _]: [f64; 4]) -> [f64; 3] {
    let lin = |c: f64| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let (r, g, b) = (lin(r), lin(g), lin(b));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    ]
}

fn from_oklab([ll, a, b]: [f64; 3]) -> String {
    let l = (ll + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let m = (ll - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let s = (ll - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    let enc = |c: f64| {
        let c = c.clamp(0.0, 1.0);
        let v = if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
        (v * 255.0).round() as u8
    };
    format!(
        "#{:02X}{:02X}{:02X}",
        enc(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s),
        enc(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s),
        enc(-0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s),
    )
}

/// Vertical gradient in user space from `y0` (colour `a`) to `y1` (colour `b`), oklab-interpolated.
fn gradient(out: &mut String, id: &str, y0: f64, y1: f64, [a, b]: [&str; 2]) -> Result<()> {
    let (la, lb) = (to_oklab(hex(a)?), to_oklab(hex(b)?));
    write!(
        out,
        r#"<linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="0" y1="{}" x2="0" y2="{}">"#,
        n(y0),
        n(y1)
    )?;
    const STEPS: usize = 8;
    for i in 0..=STEPS {
        let t = i as f64 / STEPS as f64;
        let mix = [0, 1, 2].map(|k| la[k] + (lb[k] - la[k]) * t);
        write!(out, r#"<stop offset="{}" stop-color="{}"/>"#, n(t), from_oklab(mix))?;
    }
    out.push_str("</linearGradient>");
    Ok(())
}

fn paint(color: &str) -> Result<String> {
    let [r, g, b, a] = hex(color)?;
    let c = format!("#{:02X}{:02X}{:02X}", (r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8);
    Ok(if a < 1.0 { format!(r#"fill="{c}" fill-opacity="{}""#, n(a)) } else { format!(r#"fill="{c}""#) })
}

// ---------- SVG composition ----------

/// CSS `box-shadow` list on `TILE`, painted the way browsers do (last entry first).
fn shadows(out: &mut String, defs: &mut String, list: &[Shadow], tag: &str) -> Result<()> {
    for (i, s) in list.iter().enumerate().rev() {
        let blur = if s.blur > 0.0 {
            let fid = format!("{tag}{i}");
            write!(
                defs,
                r#"<filter id="{fid}" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="{}"/></filter>"#,
                n(s.blur / 2.0)
            )?;
            format!(r#" filter="url(#{fid})""#)
        } else {
            String::new()
        };
        if s.inset {
            // Paint everywhere inside the box except a hole: the box shrunk by `spread`, offset.
            let hole = TILE.grow(-s.spread).shift(s.dx, s.dy);
            let frame = TILE.grow(s.dx.abs() + s.dy.abs() + s.blur * 2.0 + s.spread.abs() + 8.0);
            write!(
                out,
                r#"<g clip-path="url(#tile-clip)"><path fill-rule="evenodd" d="{}{}" {}{blur}/></g>"#,
                frame.path(),
                hole.path(),
                paint(s.color)?
            )?;
        } else {
            let r = TILE.grow(s.spread).shift(s.dx, s.dy);
            write!(out, r#"<path d="{}" {}{blur}/>"#, r.path(), paint(s.color)?)?;
        }
    }
    Ok(())
}

/// The `@_` with its gradient (and edge), on the 1024 grid.
fn glyph_marks(out: &mut String, defs: &mut String, art: &Artwork, g: &Glyph, tag: &str) -> Result<()> {
    gradient(defs, &format!("{tag}glyph"), GLYPH_BOX_Y.0, GLYPH_BOX_Y.1, art.glyph)?;
    let c = g.cursor;
    gradient(defs, &format!("{tag}cursor"), c.y + art.cursor_from * c.h, c.y + c.h, art.glyph)?;
    let stroke = art.edge.map(|e| format!(r#" stroke="{e}" stroke-width="1""#)).unwrap_or_default();
    write!(out, r#"<path d="{}" fill="url(#{tag}glyph)"{stroke}/>"#, g.at)?;
    if let Some(e) = art.edge {
        // CSS `outline: 1px` sits outside the box.
        write!(out, r#"<path d="{}" fill="none" stroke="{e}" stroke-width="1"/>"#, c.grow(0.5).path())?;
    }
    write!(out, r#"<path d="{}" fill="url(#{tag}cursor)"/>"#, c.path())?;
    Ok(())
}

/// The full artwork as in Paper (tile, shadows, glyph, rim) on the 1024 grid.
fn artwork_svg(art: &Artwork, g: &Glyph) -> Result<String> {
    artwork_with(art, g, "0 0 1024 1024", None)
}

/// The tile with its edge, without the empty margin of an app icon.
const FULL_TILE: &str = "88 92 848 848";

/// Browser toolbar icon (16 and 32 px): the logo with a larger `@_`, so it can be read. Shape and
/// weight stay the logo's own.
fn extension_svg(art: &Artwork, g: &Glyph) -> Result<String> {
    let mark = 1.4;
    // The box of the `@_` in glyph.svg, and its place on the tile (left and right equal, high as in the logo).
    let (x, y, w, h) = (249.97, 249.97, 441.53, 284.54);
    let left = TILE.x + (TILE.w - w * mark) / 2.0;
    let top = TILE.y + (TILE.h - h * mark) * 0.3;
    let place = format!("translate({} {}) scale({}) translate(-{x} -{y})", n(left), n(top), n(mark));
    artwork_with(art, g, FULL_TILE, Some(&place))
}

fn artwork_with(art: &Artwork, g: &Glyph, view: &str, mark: Option<&str>) -> Result<String> {
    let mut defs = String::new();
    let mut body = String::new();
    write!(defs, r#"<clipPath id="tile-clip"><path d="{}"/></clipPath>"#, TILE.path())?;
    gradient(&mut defs, "tile", TILE.y, TILE.y + TILE.h, art.tile)?;
    // Outer drop shadow under the tile, then the tile, then its inset shadows.
    let (outer, insets): (Vec<Shadow>, Vec<Shadow>) = TILE_SHADOWS.iter().partition(|s| !s.inset);
    shadows(&mut body, &mut defs, &outer, "drop")?;
    write!(body, r#"<path d="{}" fill="url(#tile)"/>"#, TILE.path())?;
    shadows(&mut body, &mut defs, &insets, "in")?;
    if let Some(place) = mark {
        write!(body, r#"<g transform="{place}">"#)?;
    }
    glyph_marks(&mut body, &mut defs, art, g, "")?;
    if mark.is_some() {
        body.push_str("</g>");
    }
    shadows(&mut body, &mut defs, art.rim, "rim")?;
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1024\" height=\"1024\" viewBox=\"{view}\">\n\
         <!-- Generated by `cargo xtask icons` from crates/app/icons/src/glyph.svg (Paper \"App Icon {}\"). -->\n\
         <defs>{defs}</defs>{body}</svg>\n",
        art.id
    ))
}

/// Icon Composer layer: only the `@_`, scaled from the 824 tile to the full-bleed 1024 canvas.
fn layer_svg(art: &Artwork, g: &Glyph) -> Result<String> {
    let mut defs = String::new();
    let mut body = String::new();
    glyph_marks(&mut body, &mut defs, art, g, "")?;
    let s = 1024.0 / TILE.w;
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1024\" height=\"1024\" viewBox=\"0 0 1024 1024\">\n\
         <!-- Generated by `cargo xtask icons`. -->\n\
         <defs>{defs}</defs><g transform=\"scale({}) translate(-100 -100)\">{body}</g></svg>\n",
        n(s)
    ))
}

fn color_json(c: &str) -> Result<String> {
    let [r, g, b, a] = hex(c)?;
    Ok(format!("srgb:{r:.5},{g:.5},{b:.5},{a:.5}"))
}

fn icon_json(light: &Artwork, dark: &Artwork) -> Result<String> {
    let fill = |a: &Artwork| -> Result<serde_json::Value> {
        Ok(serde_json::json!({
            "linear-gradient": [color_json(a.tile[0])?, color_json(a.tile[1])?],
            "orientation": { "start": { "x": 0.5, "y": 0.0 }, "stop": { "x": 0.5, "y": 1.0 } }
        }))
    };
    // A specialization list holds the default (no "appearance") and the Dark value; a plain
    // "fill"/"image-name" next to it would hide the Dark one (checked with `assetutil --info`).
    let doc = serde_json::json!({
        "fill-specializations": [{ "value": fill(light)? }, { "appearance": "dark", "value": fill(dark)? }],
        "groups": [{
            "layers": [{
                "name": "at-cursor",
                "image-name-specializations": [
                    { "value": "at-cursor.svg" },
                    { "appearance": "dark", "value": "at-cursor-dark.svg" }
                ],
                "glass": false
            }],
            "shadow": { "kind": "neutral", "opacity": 0.0 },
            "translucency": { "enabled": false, "value": 0.0 },
            "specular": false
        }],
        "supported-platforms": { "squares": ["macOS"] }
    });
    Ok(serde_json::to_string_pretty(&doc)? + "\n")
}

fn render(svg: &str, px: u32) -> Result<Vec<u8>> {
    render_with(svg, px, px, &resvg::usvg::Options::default())
}

/// Render an SVG to a PNG of the given pixel size, loading `fonts` into the
/// text engine (needed by the DMG background's DM Sans line).
fn render_with(svg: &str, w: u32, h: u32, opts: &resvg::usvg::Options<'_>) -> Result<Vec<u8>> {
    let tree = resvg::usvg::Tree::from_str(svg, opts)?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h).context("pixmap")?;
    let sx = w as f32 / tree.size().width();
    let sy = h as f32 / tree.size().height();
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(sx, sy), &mut pixmap.as_mut());
    Ok(pixmap.encode_png()?)
}

/// DMG background from `crates/app/icons/src/dmg-background.svg` (Paper 14A,
/// background alone). The Finder window is 600×400; @2x is for Retina displays.
fn dmg_background(root: &Path) -> Result<()> {
    let icons = root.join("crates/app/icons");
    let src = icons.join("src/dmg-background.svg");
    let svg = fs::read_to_string(&src).with_context(|| format!("read {}", src.display()))?;
    let opts = resvg::usvg::Options::default();
    write(&icons.join("dmg-background.png"), render_with(&svg, 600, 400, &opts)?)?;
    write(&icons.join("dmg-background@2x.png"), render_with(&svg, 1200, 800, &opts)?)?;
    Ok(())
}

fn write(path: &Path, bytes: impl AsRef<[u8]>) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, bytes).with_context(|| format!("write {}", path.display()))
}

fn icns(svg: &str, path: &Path) -> Result<()> {
    use icns::{IconFamily, IconType, Image};
    let mut family = IconFamily::new();
    for (ty, px) in [
        (IconType::RGBA32_16x16, 16),
        (IconType::RGBA32_16x16_2x, 32),
        (IconType::RGBA32_32x32, 32),
        (IconType::RGBA32_32x32_2x, 64),
        (IconType::RGBA32_128x128, 128),
        (IconType::RGBA32_128x128_2x, 256),
        (IconType::RGBA32_256x256, 256),
        (IconType::RGBA32_256x256_2x, 512),
        (IconType::RGBA32_512x512, 512),
        (IconType::RGBA32_512x512_2x, 1024),
    ] {
        let image = Image::read_png(render(svg, px)?.as_slice())?;
        family.add_icon_with_type(&image, ty)?;
    }
    let mut buf = Vec::new();
    family.write(&mut buf)?;
    write(path, buf)
}

pub fn run(root: &Path) -> Result<()> {
    let icons = root.join("crates/app/icons");
    let brand = root.join("ui/public/brand");
    let glyph = load_glyph(&icons.join("src/glyph.svg"))?;
    let by_id = |id: &str| ARTWORKS.iter().find(|a| a.id == id).expect("artwork");

    for art in &ARTWORKS {
        let svg = artwork_svg(art, &glyph)?;
        write(&brand.join(format!("app-icon-{}.svg", art.id)), &svg)?;
        write(&icons.join(format!("variants/{}.png", art.id)), render(&svg, VARIANT_PX)?)?;
    }

    // Bundle icon (macOS 14/15 and every tool that reads PNG/.icns): White.
    let white = artwork_svg(by_id("white"), &glyph)?;
    for (name, px) in [("icon.png", 1024), ("32x32.png", 32), ("128x128.png", 128), ("128x128@2x.png", 256)] {
        write(&icons.join(name), render(&white, px)?)?;
    }
    icns(&white, &icons.join("icon.icns"))?;

    // Browser extension: the logo itself where there is room, a larger mark in toolbar sizes.
    let extension = root.join("extension/icons");
    for (px, svg) in [
        (16, extension_svg(by_id("white"), &glyph)?),
        (32, extension_svg(by_id("white"), &glyph)?),
        (48, artwork_with(by_id("white"), &glyph, FULL_TILE, None)?),
        (128, artwork_with(by_id("white"), &glyph, "-37.33 -37.33 1098.67 1098.67", None)?),
    ] {
        write(&extension.join(format!("icon{px}.png")), render(&svg, px)?)?;
    }

    // Linux icon theme: hicolor PNGs 16–512 + the scalable SVG (same White artwork).
    let linux_icons = icons.join("hicolor");
    for px in [16u32, 24, 32, 48, 64, 128, 256, 512] {
        let dir = linux_icons.join(format!("{px}x{px}")).join("apps");
        write(&dir.join(format!("{}.png", product::BINARY)), render(&white, px)?)?;
    }
    write(&linux_icons.join("scalable/apps").join(format!("{}.svg", product::BINARY)), &white)?;

    // macOS 26: Icon Composer document, compiled into Assets.car by the bundler.
    let doc = icons.join("AppIcon.icon");
    write(&doc.join("icon.json"), icon_json(by_id("white"), by_id("dark"))?)?;
    write(&doc.join("Assets/at-cursor.svg"), layer_svg(by_id("white"), &glyph)?)?;
    write(&doc.join("Assets/at-cursor-dark.svg"), layer_svg(by_id("dark"), &glyph)?)?;

    dmg_background(root)?;

    println!("icons written to {} and {}", icons.display(), brand.display());
    Ok(())
}
