//! A linha desenhada percorre o primeiro lance até a borda do patamar.
//! Os dois lances usam a mesma profundidade de piso e altura de espelho.
use super::*;
use crate::kit::Layout;

pub(super) fn turn(
    s: &mut Shape,
    f: Frame,
    len: f64,
    v: &[f64],
    z: f64,
    layout: Layout,
) -> Result<(), String> {
    let side = match layout {
        Layout::Left | Layout::ReturnLeft => 1.,
        Layout::Right | Layout::ReturnRight => -1.,
        _ => return Err("Escolha uma escada em L ou U.".into()),
    };
    let n = count(v[2], 128, "Degraus")?;
    if n < 2 {
        return Err("Uma escada com patamar precisa de pelo menos dois degraus.".into());
    }
    let (w, h, t, base) = (v[0], v[1], v[3], z + v[4]);
    let first = n / 2;
    let second = n - first;
    let rise = h * first as f64 / n as f64;
    let level = base + rise;
    let labels = s.labels.len();
    flight(s, f, len, &[w, rise, first as f64, t, 0.], base, true)?;

    // X local acompanha o primeiro lance. O patamar do U ocupa a largura
    // de ambos os lances e o do L é quadrado. Não há degraus na curva.
    let back = matches!(layout, Layout::ReturnLeft | Layout::ReturnRight);
    let half = w / 2.;
    let offset = if back { side * w } else { 0. };
    let low = offset.min(0.) - half;
    let high = offset.max(0.) + half;
    f.plate(s, rect(len, low, len + w, high), level, 0., t);
    // Os dois encontros com os lances já fazem parte dos seus contornos.
    s.lines.push([f.xy([len + w, low]), f.xy([len + w, high])]);
    for y in [low, high] {
        if back || y * side < 0. {
            s.lines.push([f.xy([len, y]), f.xy([len + w, y])]);
        }
    }

    let next = if back {
        Frame {
            origin: f.xy([len, offset]),
            x: [-f.x[0], -f.x[1]],
        }
    } else {
        Frame {
            origin: f.xy([len + half, side * half]),
            x: [-side * f.x[1], side * f.x[0]],
        }
    };
    let next_len = len * second as f64 / first as f64;
    flight(
        s,
        next,
        next_len,
        &[w, h - rise, second as f64, t, 0.],
        level,
        true,
    )?;

    // Evita duas legendas sobrepostas entre os lances paralelos.
    s.labels.truncate(labels);
    s.labels.push((
        f.xy([len / 2., -side * label_offset(f, w)]),
        format!("{first} + {second} degraus"),
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::Tool;

    fn stairs(layout: Layout, steps: f64) -> Part {
        let mut p = Part::new(
            Tool::Building(BuildingTool::Stair),
            vec![[2., 1.], [2., 4.]],
        );
        p.layout = layout;
        p.values = vec![1.2, 1., steps, 0.15, 0.5];
        p
    }

    #[test]
    fn rotated_turns_preserve_landing_and_tread_spacing() {
        for (layout, side, back) in [
            (Layout::Left, 1., false),
            (Layout::Right, -1., false),
            (Layout::ReturnLeft, 1., true),
            (Layout::ReturnRight, -1., true),
        ] {
            let p = stairs(layout, 5.);
            let saved = serde_json::to_string(&p).unwrap();
            let restored: Part = serde_json::from_str(&saved).unwrap();
            assert_eq!(restored, p);
            let s = restored.shape(4.).unwrap();
            // Eixo desenhado para o norte. A esquerda fica a oeste.
            let has = |x: f64, y: f64, z: f64| {
                s.faces.iter().flatten().any(|a| {
                    (a[0] - (2. - y)).abs() < 1e-9
                        && (a[1] - (1. + x)).abs() < 1e-9
                        && (a[2] - z).abs() < 1e-9
                })
            };
            assert!(has(0., -0.6, 4.35));
            assert!(has(1.5, 0.6, 4.7));
            let far = if back { 1.8 } else { 0.6 };
            for x in [3., 4.2] {
                for y in [-side * 0.6, side * far] {
                    assert!(has(x, y, 4.9));
                    assert!(has(x, y, 4.75));
                }
            }
            for i in 1..=3 {
                let run = 1.5 * f64::from(i);
                let z = 4.9 + 0.2 * f64::from(i);
                if back {
                    assert!(has(3. - run, side * 1.8, z));
                    assert!(has(3. - run, side * 0.6, z));
                } else {
                    assert!(has(3., side * (0.6 + run), z));
                    assert!(has(4.2, side * (0.6 + run), z));
                }
            }
            assert_eq!(s.labels.len(), 1);
            assert_eq!(s.labels[0].1, "2 + 3 degraus");
            assert!(s.lines.iter().any(|[a, b]| {
                (a[1] - 5.2).abs() < 1e-9
                    && (b[1] - 5.2).abs() < 1e-9
                    && ((a[0] - b[0]).abs() - if back { 2.4 } else { 1.2 }).abs() < 1e-9
            }));
        }
    }

    #[test]
    fn turned_stairs_require_whole_steps_in_both_flights() {
        for n in [0., 1., 2.5, 129.] {
            assert!(stairs(Layout::Left, n).shape(0.).is_err());
        }
        for n in [2., 16., 128.] {
            let s = stairs(Layout::ReturnRight, n).shape(0.).unwrap();
            let mut end = s
                .faces
                .iter()
                .flatten()
                .filter(|v| (v[2] - 1.5).abs() < 1e-9);
            assert!(end.clone().any(|v| (v[1] - 1.).abs() < 1e-9));
            assert!(end.all(|v| v[1] >= 1. - 1e-9));
        }
    }
}
