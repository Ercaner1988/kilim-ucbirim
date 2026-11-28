//! Kutu-çizim (`U+2500..U+257F`) ve blok öğesi (`U+2580..U+259F`) karakterlerini
//! `%125` DPI gibi kesirli ölçeklerde kesintisiz, piksel-hizalı vektör şekilleriyle çizer.

use egui::{Color32, Painter, Rect, Stroke, pos2, vec2};

/// Karakter kutu-çizim veya blok öğesi ise doğrudan çizer ve `true` döner.
pub fn kutu_glifi_ciz(painter: &Painter, rect: Rect, ch: char, renk: Color32, ppp: f32) -> bool {
    let kod = ch as u32;
    if !(0x2500..=0x259F).contains(&kod) {
        return false;
    }

    let snap = |v: f32| (v * ppp).round() / ppp;
    let x0 = snap(rect.left());
    let x1 = snap(rect.right());
    let y0 = snap(rect.top());
    let y1 = snap(rect.bottom());
    let w = (x1 - x0).max(1.0);
    let h = (y1 - y0).max(1.0);
    let cx = snap(x0 + w * 0.5);
    let cy = snap(y0 + h * 0.5);
    let ince = (1.0 * ppp).round().max(1.0) / ppp;
    let kalin = (2.0 * ppp).round().max(2.0) / ppp;

    // Blok öğeleri (U+2580..U+259F)
    match ch {
        '▀' => {
            painter.rect_filled(Rect::from_min_max(pos2(x0, y0), pos2(x1, cy)), 0.0, renk);
            return true;
        }
        '▄' => {
            painter.rect_filled(Rect::from_min_max(pos2(x0, cy), pos2(x1, y1)), 0.0, renk);
            return true;
        }
        '█' => {
            painter.rect_filled(Rect::from_min_max(pos2(x0, y0), pos2(x1, y1)), 0.0, renk);
            return true;
        }
        '▌' => {
            painter.rect_filled(Rect::from_min_max(pos2(x0, y0), pos2(cx, y1)), 0.0, renk);
            return true;
        }
        '▐' => {
            painter.rect_filled(Rect::from_min_max(pos2(cx, y0), pos2(x1, y1)), 0.0, renk);
            return true;
        }
        '░' => {
            painter.rect_filled(
                Rect::from_min_max(pos2(x0, y0), pos2(x1, y1)),
                0.0,
                renk.gamma_multiply(0.25),
            );
            return true;
        }
        '▒' => {
            painter.rect_filled(
                Rect::from_min_max(pos2(x0, y0), pos2(x1, y1)),
                0.0,
                renk.gamma_multiply(0.50),
            );
            return true;
        }
        '▓' => {
            painter.rect_filled(
                Rect::from_min_max(pos2(x0, y0), pos2(x1, y1)),
                0.0,
                renk.gamma_multiply(0.75),
            );
            return true;
        }
        '▁' | '▂' | '▃' | '▅' | '▆' | '▇' => {
            let oran = match ch {
                '▁' => 0.125,
                '▂' => 0.25,
                '▃' => 0.375,
                '▅' => 0.625,
                '▆' => 0.75,
                _ => 0.875,
            };
            let ust = snap(y1 - h * oran);
            painter.rect_filled(Rect::from_min_max(pos2(x0, ust), pos2(x1, y1)), 0.0, renk);
            return true;
        }
        '▏' | '▎' | '▍' | '▋' | '▊' | '▉' => {
            let oran = match ch {
                '▏' => 0.125,
                '▎' => 0.25,
                '▍' => 0.375,
                '▋' => 0.625,
                '▊' => 0.75,
                _ => 0.875,
            };
            let sag = snap(x0 + w * oran);
            painter.rect_filled(Rect::from_min_max(pos2(x0, y0), pos2(sag, y1)), 0.0, renk);
            return true;
        }
        _ => {}
    }

    // Dört yönlü kollar: (sol, sag, ust, alt) -> (kalinlik: 0=yok, 1=ince, 2=kalin, 3=cift)
    let (sol, sag, ust, alt) = match ch {
        '─' => (1, 1, 0, 0),
        '━' => (2, 2, 0, 0),
        '│' => (0, 0, 1, 1),
        '┃' => (0, 0, 2, 2),
        '┌' | '╭' => (0, 1, 0, 1),
        '┐' | '╮' => (1, 0, 0, 1),
        '└' | '╰' => (0, 1, 1, 0),
        '┘' | '╯' => (1, 0, 1, 0),
        '┏' => (0, 2, 0, 2),
        '┓' => (2, 0, 0, 2),
        '┗' => (0, 2, 2, 0),
        '┛' => (2, 0, 2, 0),
        '├' => (0, 1, 1, 1),
        '┣' => (0, 2, 2, 2),
        '┤' => (1, 0, 1, 1),
        '┫' => (2, 0, 2, 2),
        '┬' => (1, 1, 0, 1),
        '┳' => (2, 2, 0, 2),
        '┴' => (1, 1, 1, 0),
        '┻' => (2, 2, 2, 0),
        '┼' => (1, 1, 1, 1),
        '╋' => (2, 2, 2, 2),
        '═' => (3, 3, 0, 0),
        '║' => (0, 0, 3, 3),
        '╔' => (0, 3, 0, 3),
        '╗' => (3, 0, 0, 3),
        '╚' => (0, 3, 3, 0),
        '╝' => (3, 0, 3, 0),
        '╠' => (0, 3, 3, 3),
        '╣' => (3, 0, 3, 3),
        '╦' => (3, 3, 0, 3),
        '╩' => (3, 3, 3, 0),
        '╬' => (3, 3, 3, 3),
        '╴' => (1, 0, 0, 0),
        '╵' => (0, 0, 1, 0),
        '╶' => (0, 1, 0, 0),
        '╷' => (0, 0, 0, 1),
        _ => return false,
    };

    let ciz = |a: egui::Pos2, b: egui::Pos2, k: f32| {
        painter.line_segment([a, b], Stroke::new(k, renk));
    };
    let ofset = (1.5 * ince).max(ince);

    for (var, a, b) in [
        (sol, pos2(x0, cy), pos2(cx, cy)),
        (sag, pos2(cx, cy), pos2(x1, cy)),
    ] {
        match var {
            1 => ciz(a, b, ince),
            2 => ciz(a, b, kalin),
            3 => {
                ciz(a - vec2(0.0, ofset), b - vec2(0.0, ofset), ince);
                ciz(a + vec2(0.0, ofset), b + vec2(0.0, ofset), ince);
            }
            _ => {}
        }
    }
    for (var, a, b) in [
        (ust, pos2(cx, y0), pos2(cx, cy)),
        (alt, pos2(cx, cy), pos2(cx, y1)),
    ] {
        match var {
            1 => ciz(a, b, ince),
            2 => ciz(a, b, kalin),
            3 => {
                ciz(a - vec2(ofset, 0.0), b - vec2(ofset, 0.0), ince);
                ciz(a + vec2(ofset, 0.0), b + vec2(ofset, 0.0), ince);
            }
            _ => {}
        }
    }
    // İnce kesişim köşesindeki yarım piksel boşluğu kapat.
    if sol == 1 || sag == 1 || ust == 1 || alt == 1 {
        painter.rect_filled(
            Rect::from_center_size(pos2(cx, cy), vec2(ince, ince)),
            0.0,
            renk,
        );
    }

    true
}
