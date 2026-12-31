//! Çalışan Claude Code oturumunu bir uçbirim bölmesine bağlar.
//!
//! Claude Code her etkileşimli oturum için `~/.claude/sessions/<süreç>.json` yazar. Süreç, bölmenin
//! kabuğundan türediyse oturum o bölmenindir.

use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use ucbirim_ayar::KayitliPencere;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClaudeOturumu {
    pid: u32,
    session_id: String,
    cwd: PathBuf,
    #[serde(default)]
    kind: String,
}

/// Kabuğa yazılacağı için yalnız UUID biçimi kabul edilir.
pub(crate) fn kimlik_gecerli(k: &str) -> bool {
    k.len() == 36 && k.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

fn oturum_klasoru() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(".claude")))
        .map(|k| k.join("sessions"))
}

/// Okunamayan ya da biçimi değişmiş kayıtlar atlanır: o sekme yalnız kabuk olarak geri açılır.
fn oturumlari_oku(klasor: &Path) -> Vec<ClaudeOturumu> {
    let Ok(girdiler) = std::fs::read_dir(klasor) else {
        return Vec::new();
    };
    girdiler
        .filter_map(|g| Some(g.ok()?.path()))
        .filter(|y| y.extension().is_some_and(|u| u == "json"))
        .filter_map(|y| serde_json::from_slice::<ClaudeOturumu>(&std::fs::read(y).ok()?).ok())
        .filter(|o| o.kind == "interactive" && kimlik_gecerli(&o.session_id))
        .collect()
}

/// `kabuk` sürecinden türeyen oturumlardan ona en yakın olanı.
fn kabugun_oturumu<'a>(
    kabuk: u32,
    ustler: &HashMap<u32, u32>,
    oturumlar: &'a [ClaudeOturumu],
) -> Option<&'a ClaudeOturumu> {
    let uzaklik = |o: &ClaudeOturumu| {
        std::iter::successors(Some(o.pid), |p| ustler.get(p).copied())
            .take(32)
            .position(|p| p == kabuk)
    };
    oturumlar
        .iter()
        .filter_map(|o| Some((uzaklik(o)?, o)))
        .min_by_key(|(u, _)| *u)
        .map(|(_, o)| o)
}

/// Kayıttaki çalışan kabukların Claude oturumlarını bulup işler.
pub(crate) fn oturumlari_isle(kayit: &mut KayitliPencere) {
    let oturumlar = oturum_klasoru().map_or_else(Vec::new, |k| oturumlari_oku(&k));
    if oturumlar.is_empty() {
        return;
    }
    let mut sistem = match System::new() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("süreçler okunamadı, Claude oturumları kaydedilmedi: {e}");
            return;
        }
    };
    sistem.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().without_tasks(),
    );
    let ustler: HashMap<u32, u32> = sistem
        .processes()
        .iter()
        .filter_map(|(p, s)| Some((p.as_u32(), s.parent()?.as_u32())))
        .collect();
    let ekler = kayit.ekler.iter_mut().flat_map(|e| &mut e.sekmeler);
    for sekme in kayit.sekmeler.iter_mut().chain(ekler) {
        sekme.kok.her_bolmede(&mut |b| {
            if let Some(o) = b.pid.and_then(|p| kabugun_oturumu(p, &ustler, &oturumlar)) {
                b.claude = Some(o.session_id.clone());
                b.dizin.clone_from(&o.cwd);
            }
        });
    }
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn kabuktan_tureyen_en_yakin_oturum_bulunur() {
        let o = |pid, k: &str| ClaudeOturumu {
            pid,
            session_id: k.into(),
            cwd: PathBuf::new(),
            kind: "interactive".into(),
        };
        // 1 kabuk → 2 pwsh → 3 claude → 4 iç kabuk → 5 iç claude; 9 başka sekmede.
        let ustler = HashMap::from([(2, 1), (3, 2), (4, 3), (5, 4), (9, 8), (8, 7)]);
        let hepsi = [o(5, "ic"), o(9, "baska"), o(3, "asil")];
        assert_eq!(
            kabugun_oturumu(1, &ustler, &hepsi).unwrap().session_id,
            "asil"
        );
        assert_eq!(
            kabugun_oturumu(7, &ustler, &hepsi).unwrap().session_id,
            "baska"
        );
        assert!(kabugun_oturumu(6, &ustler, &hepsi).is_none());
    }

    #[test]
    fn oturum_kaydi_okunur_ve_komut_tasiyan_kimlik_atilir() {
        let k = std::env::temp_dir().join(format!("kilim-claude-{}", std::process::id()));
        std::fs::create_dir_all(&k).unwrap();
        let yaz = |ad: &str, kimlik: &str, tur: &str| {
            let m = format!(
                r#"{{"pid":7,"sessionId":"{kimlik}","cwd":"C:\\a","kind":"{tur}","yeni":1}}"#
            );
            std::fs::write(k.join(ad), m).unwrap();
        };
        let iyi = "0a1b2c3d-0000-4000-8000-123456789abc";
        yaz("7.json", iyi, "interactive");
        yaz(
            "8.json",
            "x; calc.exe & echo 123456789012345678",
            "interactive",
        );
        yaz("9.json", iyi, "bg");
        std::fs::write(k.join("10.json"), "yarım").unwrap();
        std::fs::write(k.join("7.key"), "gizli").unwrap();
        let okunan = oturumlari_oku(&k);
        assert_eq!(okunan.len(), 1);
        assert_eq!(okunan[0].session_id, iyi);
        std::fs::remove_dir_all(k).unwrap();
    }
}
