//! Bölmede uzun süren işin bittiğini anlar.
//!
//! İki işaret izlenir: başlıktaki çalışma simgesi (Claude Code çalışırken `◐`, beklerken `✳` yazar)
//! ve Enter'dan sonra kabuk isteminin geri gelmesi. Tanınmayan özel istemlerde iş izlenmez.

use crate::powershell::imlece_kadar;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::term::Term;
use std::time::{Duration, Instant};

/// Bundan kısa süren iş haber verilmez.
pub const UZUN_IS: Duration = Duration::from_secs(30);
/// Claude Code adımlar arasında kısa süre bekler görünebilir; bitiş ancak bu kadar sürerse sayılır.
pub(crate) const DURULMA: Duration = Duration::from_millis(1500);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitenIs {
    pub sure: Duration,
    /// Claude Code sırayı kullanıcıya bıraktı.
    pub claude: bool,
    /// Kabuk işinde çalışan programın adı; argümanlar gizli bilgi taşıyabileceğinden alınmaz.
    pub program: Option<String>,
}

struct Komut {
    bas: Instant,
    program: Option<String>,
    /// İmleç istemden ayrıldı mı? PSReadLine Enter'da satırı baştan çizerken imleç bir an boş
    /// istemde görünür; bu, komutun bitişi sayılmasın.
    ayrildi: bool,
}

#[derive(Default)]
pub(crate) struct IsTakibi {
    /// Başlık simgesiyle izlenen iş.
    simgeli: Option<Instant>,
    /// Enter ile başlayan kabuk komutu.
    komut: Option<Komut>,
    biten: Option<(Instant, BitenIs)>,
}

fn calisiyor_simgesi(c: char) -> bool {
    matches!(c, '\u{2801}'..='\u{28FF}' | '◐'..='◓')
}

impl IsTakibi {
    /// Yeni başlığı işler; haber verilecek bir iş bittiyse `true`.
    pub(crate) fn baslik(&mut self, baslik: &str, an: Instant) -> bool {
        let simge = baslik.trim_start().chars().next().unwrap_or(' ');
        let calisiyor = calisiyor_simgesi(simge);
        if calisiyor || simge == '✳' {
            // Bu programın kendi işaretleri var; kapanışı ayrıca haber olmasın.
            self.komut = None;
        }
        if calisiyor {
            if self.simgeli.is_none() {
                // Durulmadan yeniden başladıysa aynı iş sürüyordur.
                let onceki = self.biten.take().filter(|(bitis, b)| {
                    b.program.is_none() && an.duration_since(*bitis) < DURULMA
                });
                self.simgeli = Some(
                    onceki.map_or(an, |(bitis, b)| bitis.checked_sub(b.sure).unwrap_or(bitis)),
                );
            }
            return false;
        }
        let Some(bas) = self.simgeli.take() else {
            return false;
        };
        self.bitir(bas, an, simge == '✳', None)
    }

    pub(crate) fn komut_basladi(&mut self, komut: &str, an: Instant) {
        self.komut = Some(Komut {
            bas: an,
            program: program_adi(komut),
            ayrildi: false,
        });
    }

    pub(crate) fn komut_suruyor(&self) -> bool {
        self.komut.is_some()
    }

    /// Komut sürerken gelen çıktıdan sonra isteme bakar (`istem`: isteme yazılı metin, imleç istemde
    /// değilse `None`); haber verilecek bir iş bittiyse `true`.
    pub(crate) fn cikti_geldi(&mut self, istem: Option<&str>, an: Instant) -> bool {
        if let (None, Some(k)) = (istem, &mut self.komut) {
            k.ayrildi = true;
        }
        if istem != Some("") {
            return false;
        }
        let Some(k) = self.komut.take_if(|k| k.ayrildi) else {
            return false;
        };
        self.bitir(k.bas, an, false, k.program)
    }

    fn bitir(&mut self, bas: Instant, an: Instant, claude: bool, program: Option<String>) -> bool {
        let sure = an.duration_since(bas);
        if sure < UZUN_IS && self.kalan_durulma(an).is_some() {
            return false; // Haberi bekleyen uzun işin üstüne yazılmaz.
        }
        // Kısa iş de saklanır: durulmadan yeniden başlayan uzun işin baştaki parçası olabilir.
        self.biten = Some((
            an,
            BitenIs {
                sure,
                claude,
                program,
            },
        ));
        sure >= UZUN_IS
    }

    #[cfg(test)]
    pub(crate) fn son_biten(&self) -> Option<&BitenIs> {
        self.biten.as_ref().map(|(_, is)| is)
    }

    /// Biten uzun iş durulmayı bekliyorsa kalan süre.
    pub(crate) fn kalan_durulma(&self, an: Instant) -> Option<Duration> {
        let (bitis, is) = self.biten.as_ref()?;
        (is.sure >= UZUN_IS).then(|| DURULMA.saturating_sub(an.duration_since(*bitis)))
    }

    /// Durulan uzun işi bir kez verir.
    pub(crate) fn al(&mut self, an: Instant) -> Option<BitenIs> {
        let (_, is) = self
            .biten
            .take_if(|(bitis, _)| an.duration_since(*bitis) >= DURULMA)?;
        (is.sure >= UZUN_IS).then_some(is)
    }
}

/// `C:\araclar\cargo.exe build --token x` → `cargo.exe`.
fn program_adi(komut: &str) -> Option<String> {
    let uygun = |c: &char| c.is_alphanumeric() || r"-_./\:".contains(*c);
    let yol: String = komut.trim_start().chars().take_while(uygun).collect();
    let ad = yol.rsplit(['/', '\\']).next()?;
    (!ad.is_empty()).then(|| ad.to_owned())
}

/// Satır tanınan bir kabuk istemiyle başlıyorsa ondan sonra yazılanı döndürür.
fn istemden_sonra(satir: &str) -> Option<&str> {
    if let Some((istem, kalan)) = satir.split_once('>') {
        let b = istem.as_bytes();
        let cmd = b.first().is_some_and(u8::is_ascii_alphabetic) && b[1..].starts_with(b":\\");
        let powershell = istem.starts_with("PS ") || istem.contains(" PS ");
        if cmd || powershell {
            return Some(kalan);
        }
    }
    // Git Bash istemi ayrı satırda yalnız `$ `, WSL'de `ali@pc:~$ ` biçimindedir.
    let kimlikli = |istem: &str| istem.contains('@') && istem.contains(':');
    if let Some((istem, kalan)) = satir.split_once("$ ")
        && (istem.is_empty() || kimlikli(istem))
    {
        return Some(kalan);
    }
    // Kök kullanıcı: `root@pc:~# `. Yalnız `# ` Markdown başlığı da olabilir, sayılmaz.
    let (istem, kalan) = satir.split_once("# ")?;
    kimlikli(istem).then_some(kalan)
}

/// İmleç kabuk istemindeyse isteme yazılmış komut (boş olabilir).
pub(crate) fn istemdeki_komut<T: EventListener>(term: &Term<T>) -> Option<String> {
    istemden_sonra(&imlece_kadar(term)).map(|k| k.trim().to_owned())
}

#[cfg(test)]
mod sinama {
    use super::*;

    fn sn(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    #[test]
    fn claude_uzun_calisip_bekleyince_bir_kez_haber_verir() {
        let t = Instant::now();
        let mut i = IsTakibi::default();
        i.komut_basladi("claude", t);
        assert!(!i.baslik("✳ iş", t));
        assert!(!i.cikti_geldi(None, t));
        assert!(
            !i.cikti_geldi(Some(""), t + sn(500)),
            "claude'dan çıkış haber değil"
        );

        assert!(!i.baslik("◐ iş", t));
        assert!(!i.baslik("⠂ iş", t + sn(20)));
        // Adım arasında bir an bekler görünür, sonra sürer.
        assert!(i.baslik("✳ iş", t + sn(40)));
        assert_eq!(i.al(t + sn(40)), None);
        assert_eq!(i.kalan_durulma(t + sn(41)), Some(DURULMA - sn(1)));
        assert!(!i.baslik("◑ iş", t + sn(41)));
        assert_eq!(i.al(t + sn(60)), None);
        assert!(i.baslik("✳ iş", t + sn(70)));
        let beklenen = BitenIs {
            sure: sn(70),
            claude: true,
            program: None,
        };
        assert_eq!(i.al(t + sn(72)), Some(beklenen));
        assert_eq!(i.al(t + sn(73)), None);
        assert_eq!(i.kalan_durulma(t + sn(73)), None);
    }

    #[test]
    fn kabuk_komutu_istem_donunce_biter_kisasi_haber_olmaz() {
        let t = Instant::now();
        let mut i = IsTakibi::default();
        i.komut_basladi(r"C:\a\cargo.exe build --token gizli", t);
        assert!(!i.cikti_geldi(Some(""), t), "satır yeniden çiziliyor");
        assert!(!i.cikti_geldi(None, t));
        assert!(i.cikti_geldi(Some(""), t + sn(90)));
        assert!(!i.cikti_geldi(Some(""), t + sn(91)));
        let is = i.al(t + sn(92)).unwrap();
        assert_eq!((is.sure, is.claude), (sn(90), false));
        assert_eq!(is.program.as_deref(), Some("cargo.exe"));

        i.komut_basladi("ls", t);
        assert!(!i.cikti_geldi(None, t));
        assert!(!i.cikti_geldi(Some(""), t + sn(2)));
        assert_eq!(i.kalan_durulma(t + sn(2)), None);
        assert_eq!(i.al(t + sn(9)), None);

        // Uzun işin haberi beklerken biten kısa iş onu silmez.
        i.komut_basladi("uzun", t);
        assert!(!i.cikti_geldi(None, t));
        assert!(i.cikti_geldi(Some(""), t + sn(33)));
        i.komut_basladi("kisa", t + sn(33));
        assert!(!i.cikti_geldi(None, t + sn(33)));
        assert!(!i.cikti_geldi(Some(""), t + sn(34)));
        assert_eq!(i.al(t + sn(35)).unwrap().sure, sn(33));
        assert_eq!(program_adi("$env:ANAHTAR='gizli'; x"), None);
    }

    #[test]
    fn istemler_taninir_program_ciktisi_taninmaz() {
        for (satir, kalan) in [
            (r"PS C:\iş> cargo b", " cargo b"),
            (r"(venv) PS C:\> ", " "),
            (r"C:\iş>dir", "dir"),
            ("$ ls", "ls"),
            ("ali@pc:~/iş$ ", ""),
            ("root@pc:~# make", "make"),
        ] {
            assert_eq!(istemden_sonra(satir), Some(kalan), "{satir}");
        }
        for satir in [
            "",
            "> ",
            ">>> x",
            "a -> b",
            "fiyat 5$ oldu",
            "# baslik",
            "❯ yaz",
        ] {
            assert_eq!(istemden_sonra(satir), None, "{satir}");
        }
    }
}
