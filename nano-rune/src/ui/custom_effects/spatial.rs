//! The 3D Spatial effect's radar and height arc (`core/ui/ts/spatialPanner.ts`).

use super::*;
use rune::Key;

const H: f32 = 190.0;
const PAD: f32 = 10.0;
const PUCK: f32 = 8.0;
const DISTANCE: (f64, f64) = (0.2, 10.0);

const GRID: u32 = 0x1AFFFFFF;
const HEAD: u32 = 0x52FFFFFF;
const LABEL: u32 = 0x9EFFFFFF;
const LABEL_MUTED: u32 = 0x47FFFFFF;
const ANCHOR: u32 = 0x61FFFFFF;
const SOURCE: u32 = 0xF248A8E0;
const SOURCE_BEHIND: u32 = 0xD9967AD0;
const TRAIL: u32 = 0x4D48A8E0;
const SHADOW: u32 = 0x59000000;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Position {
    azimuth: f64,
    elevation: f64,
    distance: f64,
}

const HOME: Position = Position {
    azimuth: 0.0,
    elevation: 0.0,
    distance: 1.5,
};

/// To (-180, 180].
fn wrap_degrees(deg: f64) -> f64 {
    let d = (deg + 180.0).rem_euclid(360.0) - 180.0;

    if d <= -180.0 { 180.0 } else { d }
}

/// Distance by its log, so the near field gets most of the radar.
fn distance_to_norm(d: f64) -> f64 {
    let (lo, hi) = DISTANCE;
    (d.clamp(lo, hi) / lo).ln() / (hi / lo).ln()
}

fn norm_to_distance(n: f64) -> f64 {
    let (lo, hi) = DISTANCE;
    lo * (n.clamp(0.0, 1.0) * (hi / lo).ln()).exp()
}

/// 0 dead ahead, 1 directly behind.
fn backness(p: &Position) -> f64 {
    0.5 - 0.5 * p.azimuth.to_radians().cos() * p.elevation.to_radians().cos()
}

/// Where the radar and the arc are in a canvas of this width.
#[derive(Clone, Copy)]
struct Layout {
    cx: f32,
    inner: f32,
    outer: f32,
    arc_left: f32,
    arc_x: f32,
    arc_r: f32,
}

const CY: f32 = H / 2.0;

impl Layout {
    fn new(width: f32) -> Self {
        let pane = (width * 0.26).clamp(60.0, 96.0);
        let arc_left = width - pane;
        let outer = (arc_left - PAD * 2.0).min(H - PAD * 2.0) / 2.0;
        Self {
            cx: PAD + outer,
            inner: (outer * 0.28).min(22.0),
            outer,
            arc_left,
            arc_x: arc_left + pane * 0.34,
            arc_r: (pane * 0.55).min(H / 2.0 - PAD - 8.0),
        }
    }

    fn ring(&self, distance: f64) -> f32 {
        self.inner + (self.outer - self.inner) * distance_to_norm(distance) as f32
    }

    fn radar_point(&self, azimuth: f64, distance: f64) -> [f32; 2] {
        let (sin, cos) = azimuth.to_radians().sin_cos();
        let r = self.ring(distance);
        [self.cx + r * sin as f32, CY - r * cos as f32]
    }

    fn arc_point(&self, elevation: f64) -> [f32; 2] {
        let (sin, cos) = elevation.to_radians().sin_cos();
        [self.arc_x + self.arc_r * cos as f32, CY - self.arc_r * sin as f32]
    }

    /// The position a pointer on the radar means; `fine` goes a quarter of the way from `from`.
    fn radar_position(&self, x: f32, y: f32, from: &Position, fine: bool) -> Position {
        let (dx, dy) = (x - self.cx, y - CY);
        let radius = dx.hypot(dy);
        // At the centre the angle means nothing.
        let azimuth = if radius < 2.0 {
            from.azimuth
        } else {
            wrap_degrees(f64::from(dx.atan2(-dy)).to_degrees())
        };
        let distance = norm_to_distance(f64::from((radius - self.inner) / (self.outer - self.inner).max(1.0)));

        if fine {
            Position {
                azimuth: wrap_degrees(from.azimuth + wrap_degrees(azimuth - from.azimuth) * 0.25),
                distance: from.distance + (distance - from.distance) * 0.25,
                ..*from
            }
        } else {
            Position {
                azimuth,
                distance,
                ..*from
            }
        }
    }

    fn arc_position(&self, x: f32, y: f32, from: &Position, fine: bool) -> Position {
        let (dx, dy) = ((x - self.arc_x).max(0.0), CY - y);
        let raw = if dx.hypot(dy) < 2.0 {
            from.elevation
        } else {
            f64::from(dy.atan2(dx)).to_degrees()
        };
        let share = if fine { 0.25 } else { 1.0 };
        Position {
            elevation: from.elevation + (raw.clamp(-90.0, 90.0) - from.elevation) * share,
            ..*from
        }
    }
}

/// The arrows' step from a position, or none for another key (`handleKeyDown`).
fn key_step(p: &Position, key: &Key, fine: bool, alt: bool) -> Option<Position> {
    let turn = if fine { 1.0 } else { 5.0 };
    let walk = if fine { 0.05 } else { 0.25 };
    let step = |azimuth: f64, elevation: f64, distance: f64| Position {
        azimuth: wrap_degrees(p.azimuth + azimuth),
        elevation: (p.elevation + elevation).clamp(-90.0, 90.0),
        distance: (p.distance + distance).clamp(DISTANCE.0, DISTANCE.1),
    };
    Some(match key {
        Key::Left => step(-turn, 0.0, 0.0),
        Key::Right => step(turn, 0.0, 0.0),
        Key::Up if alt => step(0.0, 0.0, -walk),
        Key::Down if alt => step(0.0, 0.0, walk),
        Key::Up => step(0.0, turn, 0.0),
        Key::Down => step(0.0, -turn, 0.0),
        Key::Home => HOME,
        _ => return None,
    })
}

fn node_position(node: &GraphNode) -> Position {
    Position {
        azimuth: wrap_degrees(node.param("azimuth", HOME.azimuth)),
        elevation: node.param("elevation", HOME.elevation).clamp(-90.0, 90.0),
        distance: node.param("distance", HOME.distance).clamp(DISTANCE.0, DISTANCE.1),
    }
}

/// Sends the parts of `to` that differ from where the node is.
fn set_position(s: &mut AppState, node_id: &str, to: Position) {
    let Some(now) = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(node_id))
        .map(node_position)
    else {
        return;
    };

    for (key, from, to, unit) in [
        ("azimuth", now.azimuth, to.azimuth, 10.0),
        ("elevation", now.elevation, to.elevation, 10.0),
        ("distance", now.distance, to.distance, 100.0),
    ] {
        let to = (to * unit).round() / unit;

        if (to - from).abs() > 1e-6 {
            s.proto.set_node_param(&mut s.client, node_id, key, to);
        }
    }
}

fn circle(center: [f32; 2], r: f32) -> Path {
    let mut path = Path::new();

    for i in 0..=64 {
        let (sin, cos) = (i as f32 / 64.0 * std::f32::consts::TAU).sin_cos();
        let p = [center[0] + cos * r, center[1] + sin * r];
        path = if i == 0 { path.move_to(p) } else { path.line_to(p) };
    }

    path
}

pub(super) fn build_spatial_3d_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let width = s.dynamic_widths.get("spatial").copied().unwrap_or(560.0).max(160.0);
    let layout = Layout::new(width);
    let speakers = node.param("listenMode", 0.0) >= 0.5;
    let anchor = node_position(node);
    let live = s.client.ext.spatial.get(&node.id);
    // Where it is heard, once the engine says; else where it was put.
    let shown = live.map_or(anchor, |l| Position {
        azimuth: wrap_degrees(l.azimuth),
        elevation: l.elevation,
        distance: l.distance,
    });
    let cx = layout.cx;
    let [grid, head, label, muted] = [GRID, HEAD, LABEL, LABEL_MUTED].map(argb);
    let small = |t: String, colour: Color| text(t).font(theme.ui_font(9.0, 400.0)).color(colour);
    // Centred on `x`.
    let centred = |t: &str, x: f32, y: f32, colour: Color| {
        row()
            .absolute(x - 40.0, y)
            .w(80.0)
            .justify_center()
            .child(small(t.to_string(), colour))
    };
    let mut labels: Vec<El> = Vec::new();
    let mut sh = Shape::new().view_box(width, H);

    for metres in [0.5, 1.0, 2.0, 5.0, 10.0] {
        let r = layout.ring(metres);
        sh = sh.stroke_path(&circle([cx, CY], r), 1.0, LineCap::Butt, grid);

        if r > layout.inner + 12.0 {
            labels.push(small(format!("{metres}m"), muted).absolute(cx + 3.0, CY - r + 1.0));
        }
    }

    sh = sh
        .line(
            [cx - layout.outer, CY],
            [cx + layout.outer, CY],
            1.0,
            LineCap::Butt,
            grid,
        )
        .line(
            [cx, CY - layout.outer],
            [cx, CY + layout.outer],
            1.0,
            LineCap::Butt,
            grid,
        );

    // Speakers cannot put a source behind the listener: that half is knocked back.
    if speakers {
        let rear: Vec<[f32; 2]> = (0..=32)
            .map(|i| {
                let (sin, cos) = (i as f32 / 32.0 * std::f32::consts::PI).sin_cos();
                [cx + cos * layout.outer, CY + sin * layout.outer]
            })
            .collect();
        sh = sh.fill(rear, argb(SHADOW));
    }

    // The listener, looking up the screen.
    let head_r = layout.inner * 0.55;
    sh = sh
        .stroke_path(&circle([cx, CY], head_r), 1.5, LineCap::Butt, head)
        .stroke(
            vec![
                [cx - 3.0, CY - head_r],
                [cx, CY - head_r - 5.0],
                [cx + 3.0, CY - head_r],
            ],
            1.5,
            head,
        );
    labels.push(centred(tr("common.front"), cx, CY - layout.outer - 3.0, label));
    labels.push(centred(
        if speakers {
            tr("common.behind")
        } else {
            tr("common.behindCaps")
        },
        cx,
        CY + layout.outer - 9.0,
        label,
    ));
    labels.push(small("L".into(), label).absolute(cx - layout.outer - 8.0, CY - 6.0));
    labels.push(small("R".into(), label).absolute(cx + layout.outer + 2.0, CY - 6.0));

    if let Some(l) = live.filter(|l| l.moving) {
        let count = l.trail.len() as f32;

        for (i, pair) in l.trail.windows(2).enumerate() {
            let at = |p: (f32, f32)| layout.radar_point(f64::from(p.0), f64::from(p.1));
            let fade = (i + 1) as f32 / count * 0.8;
            let ink = argb(TRAIL);
            sh = sh.line(
                at(pair[0]),
                at(pair[1]),
                1.5,
                LineCap::Butt,
                set_alpha(ink, 0.30 * fade),
            );
        }

        // Where it was put, while it moves away from there.
        let put = layout.radar_point(anchor.azimuth, anchor.distance);
        let dashes = rune::StrokeStyle::new().with_dash_array([3.0, 3.0]);
        sh = sh.stroke_path_styled(&circle(put, PUCK - 1.0), 1.5, &dashes, argb(ANCHOR));
    }

    // Further away is smaller; behind is another, dimmer colour.
    let back = backness(&shown) as f32;
    let ink = argb(if back > 0.5 { SOURCE_BEHIND } else { SOURCE });
    let puck = layout.radar_point(shown.azimuth, shown.distance);
    let r = PUCK * (1.25 - 0.5 * distance_to_norm(shown.distance) as f32);
    sh = fill_circle(sh, [puck[0], puck[1] + 2.0], r * 0.9, argb(SHADOW));
    sh = fill_circle(sh, puck, r, set_alpha(ink, 0.95 * (1.0 - 0.35 * back)));

    // Height, which speakers barely give.
    let dim = |c: Color, alpha: f32| if speakers { set_alpha(c, alpha * 0.35) } else { c };
    let (ax, ar) = (layout.arc_x, layout.arc_r);
    let mut arc = Path::new();

    for i in 0..=32 {
        let p = layout.arc_point(-90.0 + f64::from(i) * 180.0 / 32.0);
        arc = if i == 0 { arc.move_to(p) } else { arc.line_to(p) };
    }

    let at = layout.arc_point(shown.elevation);
    let dots = rune::StrokeStyle::new().with_dash_array([2.0, 3.0]);
    sh = sh
        .stroke_path(&arc, 1.0, LineCap::Butt, dim(grid, 0.10))
        .line([ax - 4.0, CY], [ax + ar + 4.0, CY], 1.0, LineCap::Butt, dim(grid, 0.10))
        .stroke_path(&circle([ax, CY], 5.0), 1.5, LineCap::Butt, dim(head, 0.32))
        .stroke_styled(vec![at, [at[0], CY]], false, 1.0, dots, dim(grid, 0.10));
    sh = fill_circle(sh, at, 6.0, dim(ink, 0.95));
    labels.push(centred(
        tr_upper("common.up"),
        ax + 6.0,
        CY - ar - 14.0,
        dim(muted, 0.28),
    ));
    labels.push(centred(tr("effects.down"), ax + 6.0, CY + ar + 2.0, dim(muted, 0.28)));

    let mut lines = vec![
        format!(
            "{:.0}°  {:+.0}°",
            shown.azimuth.round() + 0.0,
            shown.elevation.round() + 0.0
        ),
        format!("{:.2} m", shown.distance),
    ];

    if let Some(l) = live {
        lines.push(tr_args("app.itdS", &[("itdUs", &format!("{:.0}", l.itd_us))]));
        lines.push(tr_args(
            "app.ildDb",
            &[("ildDb", &""), ("ildDb2", &format!("{:+.1}", l.ild_db))],
        ));
    }

    labels.extend(
        lines
            .into_iter()
            .enumerate()
            .map(|(i, line)| small(line, label).absolute(4.0, 3.0 + i as f32 * 11.0)),
    );

    let (nid, nid_key) = (node.id.clone(), node.id.clone());
    let surface = el()
        .key(format!("sp3d/{}", node.id))
        .w_full()
        .h(H)
        .cursor(Cursor::Grab)
        .focusable(true)
        .role("application")
        .label(accessible_label(&anchor))
        .help(tr("effects.dragTheRadarToPan"))
        .on_layout_tx(|s: &mut AppState, r, tx| {
            if (s.dynamic_widths.get("spatial").copied().unwrap_or(0.0) - r[2]).abs() > 1.0 {
                s.dynamic_widths.insert("spatial".to_string(), r[2]);
            } else {
                tx.live_only();
            }
        })
        .on_key(move |s: &mut AppState, key, tx: &mut Tx| {
            let mods = tx.mods();
            let Some(now) = s
                .client
                .active_preset
                .as_ref()
                .and_then(|p| p.graph.find_node(&nid_key))
                .map(node_position)
            else {
                return false;
            };
            let Some(next) = key_step(&now, &key.key, mods.shift, mods.alt) else {
                return false;
            };
            set_position(s, &nid_key, next);
            true
        })
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| {
            // 1 for the radar, 2 for the arc.
            if d.phase == Phase::Down {
                let on_radar = (d.x - layout.cx).hypot(d.y - CY) <= layout.outer + 12.0;
                d.data = if d.x >= layout.arc_left {
                    2.0
                } else if on_radar {
                    1.0
                } else {
                    0.0
                };

                // A double-click takes back only what was double-clicked.
                if d.clicks >= 2 && d.data > 0.0 {
                    let now = anchor;
                    let to = if d.data > 1.5 {
                        Position { elevation: 0.0, ..now }
                    } else {
                        Position {
                            elevation: now.elevation,
                            ..HOME
                        }
                    };
                    set_position(s, &nid, to);
                    d.data = 0.0;
                    return;
                }
            }

            if d.data < 0.5 || d.phase == Phase::Up {
                return;
            }

            let Some(now) = s
                .client
                .active_preset
                .as_ref()
                .and_then(|p| p.graph.find_node(&nid))
                .map(node_position)
            else {
                return;
            };
            let fine = tx.mods().shift || d.press_mods().shift;
            let to = if d.data > 1.5 {
                layout.arc_position(d.x, d.y, &now, fine)
            } else {
                layout.radar_position(d.x, d.y, &now, fine)
            };
            set_position(s, &nid, to);
        });
    let surface = apply_control_box(surface, &theme.skin.plot, None)
        .child(canvas(sh).absolute(0.0, 0.0).size(width, H))
        .children(labels);

    let hint = text(if speakers {
        tr("effects.speakerModeHeightAndBehind")
    } else {
        tr("effects.bestOnHeadphones")
    })
    .font(theme.ui_font(9.0, 500.0))
    .color(theme.text_muted());
    let help = text(tr("effects.dragTheRadarToPan"))
        .font(theme.ui_font(10.0, 400.0))
        .color(theme.text_muted())
        .wrap()
        .w_full();
    let body = col().w_full().gap(6.0).child(surface).child(help);
    crate::ui::plots::plot_card(theme, tr("effects.sourcePosition"), Some(hint), body)
}

fn accessible_label(p: &Position) -> String {
    let side = if p.azimuth.abs() < 1.0 {
        tr("effects.centreLower")
    } else if p.azimuth > 0.0 {
        tr("effects.rightLower")
    } else {
        tr("effects.leftLower")
    };
    let depth = if p.azimuth.abs() > 90.0 {
        tr("effects.behind")
    } else {
        tr("effects.inFront")
    };
    let height = if p.elevation.abs() < 1.0 {
        tr("effects.atEarLevel")
    } else if p.elevation > 0.0 {
        tr("effects.above")
    } else {
        tr("effects.below")
    };
    tr_args(
        "app.spatialPositionDegreesByDegrees",
        &[
            ("azimuth", &format!("{:.0}", p.azimuth.abs())),
            ("side", &side),
            ("depth", &depth),
            ("height", &height),
            ("elevation", &format!("{:.0}", p.elevation.abs())),
            ("distance", &format!("{:.2}", p.distance)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrows_move_the_source_and_shift_makes_them_fine() {
        let right = key_step(&HOME, &Key::Right, false, false).unwrap();
        assert_eq!(right.azimuth, 5.0);
        assert_eq!(key_step(&HOME, &Key::Left, true, false).unwrap().azimuth, -1.0);
        assert_eq!(key_step(&HOME, &Key::Up, false, false).unwrap().elevation, 5.0);
        assert_eq!(key_step(&HOME, &Key::Down, false, true).unwrap().distance, 1.75);
        assert_eq!(key_step(&right, &Key::Home, false, false), Some(HOME));
        assert_eq!(key_step(&HOME, &Key::End, false, false), None);
    }

    #[test]
    fn azimuth_takes_the_short_way_round() {
        assert_eq!(wrap_degrees(185.0), -175.0);
        assert_eq!(wrap_degrees(-180.0), 180.0);
        assert_eq!(wrap_degrees(180.0), 180.0);
        let near_back = Position { azimuth: 178.0, ..HOME };
        assert_eq!(key_step(&near_back, &Key::Right, false, false).unwrap().azimuth, -177.0);
    }

    #[test]
    fn a_point_on_the_radar_is_the_position_drawn_there() {
        let layout = Layout::new(600.0);
        let [x, y] = layout.radar_point(60.0, 3.0);
        let p = layout.radar_position(x, y, &HOME, false);
        assert!(
            (p.azimuth - 60.0).abs() < 0.01 && (p.distance - 3.0).abs() < 0.01,
            "{p:?}"
        );
        let [x, y] = layout.arc_point(-35.0);
        assert!((layout.arc_position(x, y, &HOME, false).elevation + 35.0).abs() < 0.01);
    }
}
