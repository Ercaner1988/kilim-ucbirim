//! `egui` klavye olaylarını `alacritty_terminal` / ConPTY VT kaçış dizilerine çevirir.

use egui::{Event, Key, Modifiers};
use ucbirim_cekirdek::alacritty_terminal::term::TermMode;

/// `egui::Event` listesinden tüketilmemiş tuş/metin olaylarını VT baytlarına çevirir.
pub fn olaylari_vt_yap(olaylar: &[Event], modlar: TermMode) -> Vec<u8> {
    let mut cikti = Vec::new();
    let app_cursor = modlar.contains(TermMode::APP_CURSOR);

    for olay in olaylar {
        match olay {
            Event::Text(metin) => {
                cikti.extend_from_slice(metin.as_bytes());
            }
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                if let Some(sekans) = tusu_vt_yap(*key, *modifiers, app_cursor) {
                    cikti.extend_from_slice(&sekans);
                }
            }
            _ => {}
        }
    }
    cikti
}

fn csi_mod(m: Modifiers) -> u8 {
    let mut v = 1u8;
    if m.shift {
        v += 1;
    }
    if m.alt {
        v += 2;
    }
    if m.ctrl {
        v += 4;
    }
    v
}

/// Tek bir tuşu VT kaçış dizisine çevirir (`Event::Text` ile çift gönderimi önlemek için
/// düz yazdırılabilir harfler burada yoksayılır; ancak `Ctrl+harf` ve `Alt+harf` burada üretilir).
pub fn tusu_vt_yap(tus: Key, m: Modifiers, app_cursor: bool) -> Option<Vec<u8>> {
    // Ctrl+<harf>: ASCII kontrol kodları 0x01..0x1A (`Ctrl+C` -> 0x03, `Ctrl+W` -> 0x17 vb.)
    if m.ctrl
        && !m.alt
        && let Some(kod) = ctrl_karakter_kodu(tus)
    {
        return Some(vec![kod]);
    }

    // Alt+<harf>: ESC öneki
    if m.alt
        && !m.ctrl
        && let Some(ch) = harf_karakteri(tus, m.shift)
    {
        let mut v = vec![0x1B];
        let mut buf = [0u8; 4];
        v.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
        return Some(v);
    }

    let csi = csi_mod(m);
    let mut out = Vec::new();

    match tus {
        Key::Enter => out.push(b'\r'),
        Key::Backspace => {
            if m.alt {
                out.push(0x1B);
            }
            out.push(0x7F);
        }
        Key::Tab => {
            if m.shift {
                out.extend_from_slice(b"\x1b[Z");
            } else {
                out.push(b'\t');
            }
        }
        Key::Escape => out.push(0x1B),
        Key::ArrowUp => ok_yolu(&mut out, b'A', csi, app_cursor),
        Key::ArrowDown => ok_yolu(&mut out, b'B', csi, app_cursor),
        Key::ArrowRight => ok_yolu(&mut out, b'C', csi, app_cursor),
        Key::ArrowLeft => ok_yolu(&mut out, b'D', csi, app_cursor),
        Key::Home => {
            if csi == 1 {
                out.extend_from_slice(if app_cursor { b"\x1bOH" } else { b"\x1b[H" });
            } else {
                out.extend_from_slice(format!("\x1b[1;{csi}H").as_bytes());
            }
        }
        Key::End => {
            if csi == 1 {
                out.extend_from_slice(if app_cursor { b"\x1bOF" } else { b"\x1b[F" });
            } else {
                out.extend_from_slice(format!("\x1b[1;{csi}F").as_bytes());
            }
        }
        Key::Insert => tilde_yolu(&mut out, 2, csi),
        Key::Delete => tilde_yolu(&mut out, 3, csi),
        Key::PageUp => tilde_yolu(&mut out, 5, csi),
        Key::PageDown => tilde_yolu(&mut out, 6, csi),
        Key::F1 => f_yolu(&mut out, b'P', csi),
        Key::F2 => f_yolu(&mut out, b'Q', csi),
        Key::F3 => f_yolu(&mut out, b'R', csi),
        Key::F4 => f_yolu(&mut out, b'S', csi),
        Key::F5 => tilde_yolu(&mut out, 15, csi),
        Key::F6 => tilde_yolu(&mut out, 17, csi),
        Key::F7 => tilde_yolu(&mut out, 18, csi),
        Key::F8 => tilde_yolu(&mut out, 19, csi),
        Key::F9 => tilde_yolu(&mut out, 20, csi),
        Key::F10 => tilde_yolu(&mut out, 21, csi),
        Key::F11 => tilde_yolu(&mut out, 23, csi),
        Key::F12 => tilde_yolu(&mut out, 24, csi),
        _ => return None,
    }

    Some(out)
}

fn ok_yolu(out: &mut Vec<u8>, son: u8, csi: u8, app_cursor: bool) {
    if csi == 1 {
        out.push(0x1B);
        out.push(if app_cursor { b'O' } else { b'[' });
        out.push(son);
    } else {
        out.extend_from_slice(format!("\x1b[1;{csi}{}", son as char).as_bytes());
    }
}

fn tilde_yolu(out: &mut Vec<u8>, kod: u8, csi: u8) {
    if csi == 1 {
        out.extend_from_slice(format!("\x1b[{kod}~").as_bytes());
    } else {
        out.extend_from_slice(format!("\x1b[{kod};{csi}~").as_bytes());
    }
}

fn f_yolu(out: &mut Vec<u8>, son: u8, csi: u8) {
    if csi == 1 {
        out.extend_from_slice(&[0x1B, b'O', son]);
    } else {
        out.extend_from_slice(format!("\x1b[1;{csi}{}", son as char).as_bytes());
    }
}

fn ctrl_karakter_kodu(tus: Key) -> Option<u8> {
    Some(match tus {
        Key::A => 0x01,
        Key::B => 0x02,
        Key::C => 0x03,
        Key::D => 0x04,
        Key::E => 0x05,
        Key::F => 0x06,
        Key::G => 0x07,
        Key::H => 0x08,
        Key::I => 0x09,
        Key::J => 0x0A,
        Key::K => 0x0B,
        Key::L => 0x0C,
        Key::M => 0x0D,
        Key::N => 0x0E,
        Key::O => 0x0F,
        Key::P => 0x10,
        Key::Q => 0x11,
        Key::R => 0x12,
        Key::S => 0x13,
        Key::T => 0x14,
        Key::U => 0x15,
        Key::V => 0x16,
        Key::W => 0x17,
        Key::X => 0x18,
        Key::Y => 0x19,
        Key::Z => 0x1A,
        Key::OpenBracket => 0x1B,
        Key::Backslash => 0x1C,
        Key::CloseBracket => 0x1D,
        Key::Space => 0x00,
        _ => return None,
    })
}

fn harf_karakteri(tus: Key, shift: bool) -> Option<char> {
    let ch = match tus {
        Key::A => 'a',
        Key::B => 'b',
        Key::C => 'c',
        Key::D => 'd',
        Key::E => 'e',
        Key::F => 'f',
        Key::G => 'g',
        Key::H => 'h',
        Key::I => 'i',
        Key::J => 'j',
        Key::K => 'k',
        Key::L => 'l',
        Key::M => 'm',
        Key::N => 'n',
        Key::O => 'o',
        Key::P => 'p',
        Key::Q => 'q',
        Key::R => 'r',
        Key::S => 's',
        Key::T => 't',
        Key::U => 'u',
        Key::V => 'v',
        Key::W => 'w',
        Key::X => 'x',
        Key::Y => 'y',
        Key::Z => 'z',
        _ => return None,
    };
    Some(if shift { ch.to_ascii_uppercase() } else { ch })
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn cli_kontrol_tuslari_dogru_uretir() {
        assert_eq!(
            tusu_vt_yap(Key::C, Modifiers::CTRL, false),
            Some(vec![0x03])
        );
        assert_eq!(
            tusu_vt_yap(Key::W, Modifiers::CTRL, false),
            Some(vec![0x17])
        );
        assert_eq!(
            tusu_vt_yap(Key::R, Modifiers::CTRL, false),
            Some(vec![0x12])
        );
        assert_eq!(
            tusu_vt_yap(Key::ArrowUp, Modifiers::NONE, true),
            Some(b"\x1bOA".to_vec())
        );
    }
}
