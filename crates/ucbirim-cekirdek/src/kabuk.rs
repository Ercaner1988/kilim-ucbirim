//! Bilgisayarda kurulu kabukların otomatik algılanması (Windows PowerShell, CMD,
//! PowerShell 7, Git Bash, WSL dağıtımları, VS Developer kabukları, Alacritty/özel kalıplar).

use std::path::{Path, PathBuf};
use std::process::Command;
use ucbirim_ayar::OzelKabuk;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KabukTuru {
    PowerShell,
    Cmd,
    Pwsh,
    GitBash,
    Wsl,
    VsDevCmd,
    VsDevPs,
    Ozel,
}

impl KabukTuru {
    /// Kabuk simge rozeti için kısa kimlik etiketi ve ayırt edici kısaltma.
    pub fn rozet(self) -> &'static str {
        match self {
            Self::PowerShell => "PS",
            Self::Cmd => "C:\\",
            Self::Pwsh => "PS7",
            Self::GitBash => "Git",
            Self::Wsl => "WSL",
            Self::VsDevCmd => "VS",
            Self::VsDevPs => "VSP",
            Self::Ozel => ">_",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KabukProfili {
    pub id: String,
    pub ad: String,
    pub program: String,
    pub argumanlar: Vec<String>,
    pub baslangic_dizini: Option<PathBuf>,
    pub tur: KabukTuru,
    pub varsayilan_mi: bool,
}

/// Kurulu tüm kabukları algılar, kullanıcı/Alacritty kalıplarını ekler ve varsayılanı işaretler.
pub fn kurulu_kabuklari_algila(
    ozeller: &[OzelKabuk],
    varsayilan_id: Option<&str>,
) -> Vec<KabukProfili> {
    let mut profiller = Vec::new();

    // 1. Windows PowerShell
    if let Some(yol) = windows_powershell_yolu() {
        profiller.push(KabukProfili {
            id: "powershell".into(),
            ad: "Windows PowerShell".into(),
            program: yol,
            argumanlar: vec!["-NoLogo".into()],
            baslangic_dizini: None,
            tur: KabukTuru::PowerShell,
            varsayilan_mi: false,
        });
    }

    // 2. Command Prompt
    if let Some(yol) = cmd_yolu() {
        profiller.push(KabukProfili {
            id: "cmd".into(),
            ad: "Command Prompt".into(),
            program: yol,
            argumanlar: Vec::new(),
            baslangic_dizini: None,
            tur: KabukTuru::Cmd,
            varsayilan_mi: false,
        });
    }

    // 3. PowerShell 7 (pwsh)
    if let Some(yol) = pwsh_yolu() {
        profiller.push(KabukProfili {
            id: "pwsh".into(),
            ad: "PowerShell 7".into(),
            program: yol,
            argumanlar: vec!["-NoLogo".into()],
            baslangic_dizini: None,
            tur: KabukTuru::Pwsh,
            varsayilan_mi: false,
        });
    }

    // 4. Git Bash
    if let Some(yol) = git_bash_yolu() {
        profiller.push(KabukProfili {
            id: "git-bash".into(),
            ad: "Git Bash".into(),
            program: yol,
            argumanlar: vec!["--login".into(), "-i".into()],
            baslangic_dizini: None,
            tur: KabukTuru::GitBash,
            varsayilan_mi: false,
        });
    }

    // 5. WSL dağıtımları
    for dagitim in wsl_dagitimlari() {
        let kucuk = dagitim.to_ascii_lowercase().replace(' ', "-");
        profiller.push(KabukProfili {
            id: format!("wsl-{kucuk}"),
            ad: dagitim.clone(),
            program: "wsl.exe".into(),
            argumanlar: vec!["-d".into(), dagitim],
            baslangic_dizini: None,
            tur: KabukTuru::Wsl,
            varsayilan_mi: false,
        });
    }

    // 6. Visual Studio Developer Command Prompt / PowerShell (kuruluysa)
    if let Some(vs_yolu) = vs_kurulum_yolu() {
        let dev_cmd = vs_yolu.join("Common7").join("Tools").join("VsDevCmd.bat");
        if dev_cmd.is_file() {
            profiller.push(KabukProfili {
                id: "vs-dev-cmd".into(),
                ad: "Developer Command Prompt for VS".into(),
                program: cmd_yolu().unwrap_or_else(|| "cmd.exe".into()),
                argumanlar: vec!["/k".into(), dev_cmd.to_string_lossy().into_owned()],
                baslangic_dizini: None,
                tur: KabukTuru::VsDevCmd,
                varsayilan_mi: false,
            });
        }
        let dev_ps = vs_yolu
            .join("Common7")
            .join("Tools")
            .join("Launch-VsDevShell.ps1");
        if dev_ps.is_file() {
            profiller.push(KabukProfili {
                id: "vs-dev-ps".into(),
                ad: "Developer PowerShell for VS".into(),
                program: pwsh_yolu()
                    .or_else(windows_powershell_yolu)
                    .unwrap_or_else(|| "powershell.exe".into()),
                argumanlar: vec![
                    "-NoExit".into(),
                    "-File".into(),
                    dev_ps.to_string_lossy().into_owned(),
                ],
                baslangic_dizini: None,
                tur: KabukTuru::VsDevPs,
                varsayilan_mi: false,
            });
        }
    }

    // 7. Alacritty yapılandırması (varsa) ve kullanıcı özel kalıpları
    if let Some(alacritty) = alacritty_kabugu_oku() {
        profiller.push(alacritty);
    }
    for o in ozeller {
        profiller.push(KabukProfili {
            id: o.id.clone(),
            ad: o.ad.clone(),
            program: o.program.clone(),
            argumanlar: o.argumanlar.clone(),
            baslangic_dizini: o.baslangic_dizini.as_ref().map(PathBuf::from),
            tur: KabukTuru::Ozel,
            varsayilan_mi: false,
        });
    }

    if profiller.is_empty() {
        profiller.push(KabukProfili {
            id: "cmd".into(),
            ad: "Command Prompt".into(),
            program: "cmd.exe".into(),
            argumanlar: Vec::new(),
            baslangic_dizini: None,
            tur: KabukTuru::Cmd,
            varsayilan_mi: true,
        });
        return profiller;
    }

    let secili_idx = varsayilan_indis(&profiller, varsayilan_id);
    profiller[secili_idx].varsayilan_mi = true;
    profiller
}

/// Açık kullanıcı seçimi varsa o kazanır; yoksa Alacritty'nin `pwsh-bun` kabuğunu
/// (node/npm Bun'a çözülmüş PowerShell 7) önerir. Alacritty yapılandırması yoksa
/// ilk algılanan kabuğa düşer. Böylece yeni Kilim Uçbirim oturumları Windows
/// PowerShell ile değil, zaten doğrulanmış Node'suz kabukla açılır.
fn varsayilan_indis(profiller: &[KabukProfili], varsayilan_id: Option<&str>) -> usize {
    varsayilan_id
        .and_then(|hedef| profiller.iter().position(|p| p.id == hedef))
        .or_else(|| profiller.iter().position(|p| p.id == "alacritty"))
        .unwrap_or(0)
}

fn sistem_koku() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

fn windows_powershell_yolu() -> Option<String> {
    let aday = sistem_koku()
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    aday.is_file()
        .then(|| aday.to_string_lossy().into_owned())
        .or_else(|| path_icinde_bul("powershell.exe"))
}

fn cmd_yolu() -> Option<String> {
    if let Some(comspec) = std::env::var_os("ComSpec") {
        let p = PathBuf::from(comspec);
        if p.is_file() {
            return Some(p.to_string_lossy().into_owned());
        }
    }
    let aday = sistem_koku().join("System32").join("cmd.exe");
    aday.is_file().then(|| aday.to_string_lossy().into_owned())
}

fn pwsh_yolu() -> Option<String> {
    for kok in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(d) = std::env::var_os(kok) {
            let aday = PathBuf::from(d)
                .join("PowerShell")
                .join("7")
                .join("pwsh.exe");
            if aday.is_file() {
                return Some(aday.to_string_lossy().into_owned());
            }
        }
    }
    path_icinde_bul("pwsh.exe")
}

fn git_bash_yolu() -> Option<String> {
    for kok in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Some(d) = std::env::var_os(kok) {
            for alt in [r"Git\bin\bash.exe", r"Programs\Git\bin\bash.exe"] {
                let aday = PathBuf::from(&d).join(alt);
                if aday.is_file() {
                    return Some(aday.to_string_lossy().into_owned());
                }
            }
        }
    }
    None
}

fn path_icinde_bul(ad: &str) -> Option<String> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let aday = dir.join(ad);
        if aday.is_file() {
            return Some(aday.to_string_lossy().into_owned());
        }
    }
    None
}

fn wsl_dagitimlari() -> Vec<String> {
    #[cfg(not(windows))]
    {
        return Vec::new();
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let Some(wsl) = path_icinde_bul("wsl.exe").or_else(|| {
            let p = sistem_koku().join("System32").join("wsl.exe");
            p.is_file().then(|| p.to_string_lossy().into_owned())
        }) else {
            return Vec::new();
        };
        let Ok(cikti) = Command::new(wsl)
            .args(["-l", "-q"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        else {
            return Vec::new();
        };
        if !cikti.status.success() {
            return Vec::new();
        }
        wsl_cikti_coz(&cikti.stdout)
    }
}

/// `wsl.exe -l -q` Windows'ta UTF-16LE (NUL baytlı) döner; boşlukları temizler.
pub(crate) fn wsl_cikti_coz(baytlar: &[u8]) -> Vec<String> {
    let metin = if baytlar.len() >= 2 && baytlar.contains(&0) {
        let u16s: Vec<u16> = baytlar
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else {
        String::from_utf8_lossy(baytlar).into_owned()
    };
    metin
        .lines()
        .map(|s| s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}' || c == '\0'))
        .filter(|s| !s.is_empty() && !s.starts_with("docker-desktop"))
        .map(str::to_string)
        .collect()
}

fn vs_kurulum_yolu() -> Option<PathBuf> {
    #[cfg(not(windows))]
    {
        return None;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let pf86 = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from)?;
        let vswhere = pf86
            .join("Microsoft Visual Studio")
            .join("Installer")
            .join("vswhere.exe");
        if !vswhere.is_file() {
            return None;
        }
        let cikti = Command::new(vswhere)
            .args(["-latest", "-property", "installationPath"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        if !cikti.status.success() {
            return None;
        }
        let yol = String::from_utf8_lossy(&cikti.stdout).trim().to_string();
        let p = PathBuf::from(yol);
        p.is_dir().then_some(p)
    }
}

/// Başlangıç dizinini Kilim verir (`--dizin`, yer imi, ayar); PowerShell'in kendi
/// `-WorkingDirectory` değişkeni onu ezer ve yol çubuğu yanlış dizini gösterir.
fn dizin_degiskenini_at(argumanlar: Vec<String>) -> Vec<String> {
    let mut kalan = Vec::with_capacity(argumanlar.len());
    let mut sira = argumanlar.into_iter();
    while let Some(a) = sira.next() {
        if a.eq_ignore_ascii_case("-WorkingDirectory") || a.eq_ignore_ascii_case("-wd") {
            sira.next();
        } else {
            kalan.push(a);
        }
    }
    kalan
}

fn alacritty_kabugu_oku() -> Option<KabukProfili> {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from)?;
    let yol = appdata.join("alacritty").join("alacritty.toml");
    let icerik = std::fs::read_to_string(yol).ok()?;
    let val: toml::Value = toml::from_str(&icerik).ok()?;
    let shell = val.get("terminal")?.get("shell")?;
    let (program, argumanlar) = match shell {
        toml::Value::String(s) => (s.clone(), Vec::new()),
        toml::Value::Table(t) => {
            let prog = t.get("program")?.as_str()?.to_string();
            let args = t
                .get("args")
                .and_then(|a| a.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            (prog, args)
        }
        _ => return None,
    };
    let ad = Path::new(&program)
        .file_stem()
        .map(|s| format!("Alacritty ({})", s.to_string_lossy()))
        .unwrap_or_else(|| "Alacritty".into());
    Some(KabukProfili {
        id: "alacritty".into(),
        ad,
        program,
        argumanlar: dizin_degiskenini_at(argumanlar),
        baslangic_dizini: None,
        tur: KabukTuru::Ozel,
        varsayilan_mi: false,
    })
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn wsl_utf16le_cikti_cozulur() {
        let ham: Vec<u16> = "Ubuntu\r\ndocker-desktop\r\nDebian\r\n"
            .encode_utf16()
            .collect();
        let baytlar: Vec<u8> = ham.into_iter().flat_map(u16::to_le_bytes).collect();
        assert_eq!(wsl_cikti_coz(&baytlar), vec!["Ubuntu", "Debian"]);
    }

    #[test]
    fn alacritty_dizin_degiskeni_atilir_otekiler_kalir() {
        let a = |v: &[&str]| v.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
        assert_eq!(
            dizin_degiskenini_at(a(&[
                "-NoLogo",
                "-workingdirectory",
                r"C:\Users\x",
                "-NoExit"
            ])),
            a(&["-NoLogo", "-NoExit"])
        );
        assert!(dizin_degiskenini_at(a(&["-wd", r"C:\"])).is_empty());
    }

    #[test]
    fn kabuk_algilama_bos_donmez() {
        let liste = kurulu_kabuklari_algila(&[], None);
        assert!(!liste.is_empty());
        assert_eq!(liste.iter().filter(|p| p.varsayilan_mi).count(), 1);
    }

    #[test]
    fn acik_secim_yoksa_alacritty_kabugu_varsayilan_olur() {
        let profiller = vec![
            KabukProfili {
                id: "powershell".into(),
                ad: "Windows PowerShell".into(),
                program: "powershell.exe".into(),
                argumanlar: Vec::new(),
                baslangic_dizini: None,
                tur: KabukTuru::PowerShell,
                varsayilan_mi: false,
            },
            KabukProfili {
                id: "alacritty".into(),
                ad: "Alacritty (pwsh-bun)".into(),
                program: r"C:\pwsh-bun.exe".into(),
                argumanlar: Vec::new(),
                baslangic_dizini: None,
                tur: KabukTuru::Ozel,
                varsayilan_mi: false,
            },
        ];
        assert_eq!(varsayilan_indis(&profiller, None), 1);
        assert_eq!(varsayilan_indis(&profiller, Some("powershell")), 0);
        assert_eq!(varsayilan_indis(&profiller, Some("yok-boyle-bir-kabuk")), 1);
    }
}
