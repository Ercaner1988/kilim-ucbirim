//! PowerShell girdi satırına, çalıştırmadan çok satırlı metin ekleme.
//!
//! PSReadLine köşeli yapıştırmayı açmaz; düz metindeki her satır sonu Enter sayılır ve satır çalışır.

use crate::pano::koseli_yapistirma_metni;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::Flags;

/// `Ctrl+J` basma ve bırakma (win32 girdi kipi: `ESC[Vk;Sc;Uc;Kd;Cs;Rc_`).
///
/// PSReadLine imlecin yerinde yeni satır açar. Satırı konsola okutan programlar (CMD,
/// PSReadLine'sız PowerShell) bunu Enter saymaz; `Shift+Enter` orada satırı çalıştırırdı.
const YENI_SATIR: &str = "\x1b[74;36;10;1;8;1_\x1b[74;36;10;0;8;1_";

/// PSReadLine satırına çalıştırılmadan eklenecek baytlar. Sekme tamamlama açacağı için boşluk olur.
pub fn powershell_ekleme_metni(metin: &str) -> String {
    koseli_yapistirma_metni(metin)
        .replace('\t', "    ")
        .replace(['\r', '\n'], YENI_SATIR)
}

fn windows_istemi_mi(satir: &str) -> bool {
    satir.split_once('>').is_some_and(|(istem, _)| {
        // `(venv) PS C:\iş>` de olur. Ters bölü, `Ctrl+J`yi Enter sayan Linux'taki pwsh'i dışlar.
        (istem.starts_with("PS ") || istem.contains(" PS ")) && istem.contains('\\')
    })
}

/// İmleç PowerShell isteminde (ya da onun `>>` devam satırında) mı?
///
/// İçeride çalışan başka bir programın (ör. `bun repl`) `Ctrl+J`yi Enter sayabilmesi yüzünden
/// kabuğun türüne değil ekrana bakılır; tanınmayan özel istemde sonuç `false` olur.
pub fn powershell_isteminde_mi<T: EventListener>(term: &Term<T>) -> bool {
    let izgara = term.grid();
    let son_sutun = Column(term.columns() - 1);
    let mut satir = izgara.cursor.point.line;
    loop {
        // Uçbirimin kırdığı satırın başına çık.
        while satir > term.topmost_line()
            && izgara[satir - 1i32][son_sutun]
                .flags
                .contains(Flags::WRAPLINE)
        {
            satir -= 1;
        }
        let metin = mantiksal_satir(term, satir);
        if windows_istemi_mi(&metin) {
            return true;
        }
        let devam = metin.trim_end() == ">>" || metin.starts_with(">> ");
        if !devam || satir <= term.topmost_line() {
            return false;
        }
        satir -= 1;
    }
}

/// İmlecin satırını (uçbirimin kırdığı satırın başından) imlece kadar okur.
pub(crate) fn imlece_kadar<T: EventListener>(term: &Term<T>) -> String {
    let izgara = term.grid();
    let imlec = izgara.cursor.point;
    let son_sutun = Column(term.columns() - 1);
    let mut satir = imlec.line;
    while satir > term.topmost_line()
        && izgara[satir - 1i32][son_sutun]
            .flags
            .contains(Flags::WRAPLINE)
    {
        satir -= 1;
    }
    let mut metin = String::new();
    while satir < imlec.line {
        metin.extend((0..term.columns()).map(|s| izgara[satir][Column(s)].c));
        satir += 1;
    }
    metin.extend((0..imlec.column.0).map(|s| izgara[satir][Column(s)].c));
    metin
}

fn mantiksal_satir<T: EventListener>(term: &Term<T>, mut satir: Line) -> String {
    let mut metin = String::new();
    loop {
        let hucreler = &term.grid()[satir];
        metin.extend((0..term.columns()).map(|s| hucreler[Column(s)].c));
        let surer = hucreler[Column(term.columns() - 1)]
            .flags
            .contains(Flags::WRAPLINE);
        if !surer || satir >= term.bottommost_line() {
            return metin;
        }
        satir += 1;
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::pty::IzgaraBoyutu;
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::term::Config;
    use alacritty_terminal::vte::ansi::Processor;

    fn istemde(vt: &str) -> bool {
        let boyut = IzgaraBoyutu {
            sutun: 30,
            satir: 6,
        };
        let mut term = Term::new(Config::default(), &boyut, VoidListener);
        let mut islemci: Processor = Processor::new();
        islemci.advance(&mut term, vt.as_bytes());
        powershell_isteminde_mi(&term)
    }

    #[test]
    fn powershell_istemi_ve_devam_satirlari_taninir() {
        for vt in [
            "PS C:\\iş> ",
            "PS C:\\iş> echo 1",
            "(venv) PS C:\\iş> ",
            "PS C:\\cok\\uzun\\bir\\dizin\\adi\\burada\\bitiyor> echo 1",
            "PS C:\\> if (1) {\r\n>> echo 1\r\n>>",
            "PS C:\\> a\r\n>> b\r\n>> c\r\n>> d\r\n>> e\r\n>> f\r\n>> g\r\n>> h",
        ] {
            assert!(istemde(vt), "{vt:?}");
        }
    }

    #[test]
    fn iceride_calisan_program_ve_oteki_kabuklar_istem_sayilmaz() {
        for vt in [
            "",
            "C:\\iş>",
            "PS C:\\> bun repl\r\n> ",
            "PS C:\\> python\r\n>>> ",
            "PS C:\\> ping x\r\nyanit",
            "PS /home/ali> ",
            "ali@pc:~$ ",
        ] {
            assert!(!istemde(vt), "{vt:?}");
        }
    }

    #[test]
    fn satir_kirilsa_da_imlece_kadar_okunur() {
        let boyut = IzgaraBoyutu {
            sutun: 10,
            satir: 4,
        };
        let mut term = Term::new(Config::default(), &boyut, VoidListener);
        let mut islemci: Processor = Processor::new();
        islemci.advance(&mut term, b"eski\r\n0123456789abcdef\x1b[3D");
        assert_eq!(imlece_kadar(&term), "0123456789abc");
    }

    #[test]
    fn ekleme_metninde_enter_sekme_ve_kacis_kalmaz() {
        let metin = powershell_ekleme_metni("a\r\n\tb\x1b[201~\rc");
        assert_eq!(metin, format!("a{YENI_SATIR}    b[201~{YENI_SATIR}c"));
        assert!(!metin.contains(['\r', '\n', '\t']));
    }
}
