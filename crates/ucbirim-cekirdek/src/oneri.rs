//! CLI girdi satırındaki soluk (`SGR 2`) öneriyi okur.
//!
//! Claude Code, boş girdi satırında bir sonraki mesaj için öneriyi soluk yazıyla gösterir. Bunu
//! dışarı bildiren bir arayüzü yok; ekrandan okunur. Koşul dardır: ekrandaki **en alttaki** istem
//! satırının (`❯` ya da `>`) içeriği baştan sona soluksa öneridir. İlk karakter ters video imleç
//! olabilir. Kullanıcının kendi yazdığı metin soluk olmadığından öneri sayılmaz.

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::{Cell, Flags};

/// Kutulu istemin yan çizgileri ve boşluklar içerik değildir.
fn bos_mu(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\0' | '│' | '┃' | '|')
}

/// Satırın içerik hücreleri; istem satırıysa istem işareti atılmış hâli `Some` içinde döner.
struct Satir<'a> {
    hucreler: Vec<&'a Cell>,
    istem: bool,
}

fn satiri_oku<T: EventListener>(term: &Term<T>, satir: usize) -> Satir<'_> {
    let izgara = &term.grid()[Line(satir as i32)];
    let mut hucreler: Vec<&Cell> = (0..term.columns())
        .map(|s| &izgara[Column(s)])
        .filter(|h| !h.flags.contains(Flags::WIDE_CHAR_SPACER))
        .collect();
    let bas = hucreler.iter().take_while(|h| bos_mu(h.c)).count();
    hucreler.drain(..bas);
    while hucreler.last().is_some_and(|h| bos_mu(h.c)) {
        hucreler.pop();
    }
    let istem = hucreler.first().is_some_and(|h| matches!(h.c, '❯' | '>'))
        && hucreler.get(1).is_none_or(|h| h.c.is_whitespace());
    if istem {
        let bas = 1 + hucreler[1..].iter().take_while(|h| bos_mu(h.c)).count();
        hucreler.drain(..bas);
    }
    Satir { hucreler, istem }
}

fn soluk_mu(hucreler: &[&Cell]) -> bool {
    hucreler
        .iter()
        .all(|h| h.c.is_whitespace() || h.flags.contains(Flags::DIM))
}

/// Uçbirim satırı kelimenin ortasından mı kırdı? CLI'nın kendi satır sonunda bayrak yoktur.
fn kelime_suruyor_mu<T: EventListener>(term: &Term<T>, satir: usize) -> bool {
    let izgara = term.grid();
    let son = &izgara[Line(satir as i32 - 1)][Column(term.columns() - 1)];
    let ilk = &izgara[Line(satir as i32)][Column(0)];
    son.flags.contains(Flags::WRAPLINE)
        && (son.flags.contains(Flags::LEADING_WIDE_CHAR_SPACER) || !son.c.is_whitespace())
        && !ilk.c.is_whitespace()
}

fn metin(hucreler: &[&Cell]) -> String {
    hucreler.iter().map(|h| h.c).collect()
}

/// Etkin CLI'nın girdi satırında bekleyen soluk öneri; yoksa `None`.
pub fn soluk_oneri<T: EventListener>(term: &Term<T>) -> Option<String> {
    let satir_sayisi = term.screen_lines();
    let (sira, istem) = (0..satir_sayisi)
        .rev()
        .map(|s| (s, satiri_oku(term, s)))
        .find(|(_, s)| s.istem)?;
    let (ilk, kalan) = istem.hucreler.split_first()?;
    // Tek başına ters video karakter öneri değil, kullanıcının yazdığının üstündeki imleçtir.
    let imlecli = ilk.flags.contains(Flags::INVERSE) && !kalan.is_empty();
    if !(imlecli || ilk.flags.contains(Flags::DIM)) || !soluk_mu(kalan) {
        return None;
    }
    let mut oneri = metin(&istem.hucreler);
    // Sığmayan öneri alt satırlarda sürer; çerçeve çizgisi ya da soluk olmayan satır bitirir.
    for s in sira + 1..satir_sayisi {
        let devam = satiri_oku(term, s);
        let cizgi = devam
            .hucreler
            .iter()
            .any(|h| matches!(h.c, '─' | '╰' | '━'));
        if devam.hucreler.is_empty() || cizgi || !soluk_mu(&devam.hucreler) {
            break;
        }
        if !kelime_suruyor_mu(term, s) {
            oneri.push(' ');
        }
        oneri.push_str(&metin(&devam.hucreler));
    }
    let oneri = oneri.replace('\u{a0}', " ").trim().to_owned();
    // Açılış ipucu (`Try "…"`) öneri değil, kullanım örneğidir.
    (!oneri.is_empty() && !oneri.starts_with("Try \"")).then_some(oneri)
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::pty::IzgaraBoyutu;
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::term::Config;
    use alacritty_terminal::vte::ansi::Processor;

    fn oku(vt: &str) -> Option<String> {
        let boyut = IzgaraBoyutu {
            sutun: 40,
            satir: 10,
        };
        let mut term = Term::new(Config::default(), &boyut, VoidListener);
        let mut islemci: Processor = Processor::new();
        islemci.advance(&mut term, vt.as_bytes());
        soluk_oneri(&term)
    }

    const CIZGI: &str = "────────────────────";

    #[test]
    fn soluk_oneri_imlecli_ve_imlecsiz_okunur() {
        let imlecli = format!(
            "{CIZGI}\r\n❯\u{a0}\x1b[7me\x1b[27m\x1b[2mvet, işle\x1b[22m\r\n{CIZGI}\r\n  \x1b[2m? for shortcuts\x1b[22m"
        );
        assert_eq!(oku(&imlecli).as_deref(), Some("evet, işle"));
        assert_eq!(
            oku("❯ \x1b[2mdevam et\x1b[22m").as_deref(),
            Some("devam et")
        );
        assert_eq!(
            oku("│ > \x1b[2mdevam et\x1b[22m        │").as_deref(),
            Some("devam et")
        );
    }

    #[test]
    fn alt_satira_tasan_oneri_birlesir() {
        let vt =
            format!("❯ \x1b[2mbirinci parça\x1b[22m\r\n  \x1b[2mikinci parça\x1b[22m\r\n{CIZGI}");
        assert_eq!(oku(&vt).as_deref(), Some("birinci parça ikinci parça"));
    }

    #[test]
    fn tek_harfli_ve_ucbirimin_kirdigi_oneri_bozulmaz() {
        assert_eq!(oku("❯ \x1b[2my\x1b[22m").as_deref(), Some("y"));
        assert_eq!(oku("❯ \x1b[7my\x1b[27m"), None);
        let uzun = "a".repeat(39);
        assert_eq!(oku(&format!("❯ \x1b[2m{uzun}\x1b[22m")), Some(uzun));
        // Kırılma boşluğa denk gelirse kelimeler bitişmez.
        let bosluklu = format!("{} bc", "a".repeat(37));
        assert_eq!(oku(&format!("❯ \x1b[2m{bosluklu}\x1b[22m")), Some(bosluklu));
    }

    #[test]
    fn yazilmis_metin_secim_listesi_ve_bos_istem_oneri_degildir() {
        for vt in [
            "❯ devam et",
            "❯ dev\x1b[2mam et\x1b[22m",
            "❯ \x1b[7m \x1b[27m",
            "❯ ",
            "❯ 1. Yes\r\n  2. No",
            "> \x1b[2meski mesaj\x1b[22m\r\n❯ yeni",
            "❯ \x1b[2mTry \"fix lint errors\"\x1b[22m",
            "PS C:\\> \x1b[2mgit status\x1b[22m",
            "",
        ] {
            assert_eq!(oku(vt), None, "{vt:?}");
        }
    }
}
