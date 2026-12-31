//! Uzun süren iş bitince, kullanıcı o sekmeye bakmıyorsa haber verir.

use super::*;
use ucbirim_cekirdek::BitenIs;

fn sure_metni(sure: Duration, dil: ArayuzDili) -> String {
    let sn = sure.as_secs();
    let (sa, dk, kalan) = (sn / 3600, sn / 60 % 60, sn % 60);
    let (s, d, k) = match dil {
        ArayuzDili::En => ("h", "min", "s"),
        _ => ("sa", "dk", "sn"),
    };
    if sa > 0 {
        format!("{sa} {s} {dk} {d}")
    } else if dk > 0 {
        format!("{dk} {d} {kalan} {k}")
    } else {
        format!("{kalan} {k}")
    }
}

/// Birlikte biten işlerin tek bildirimi; hiçbiri öbürünün üstüne yazmasın.
fn toplu_haber(
    mut haberler: Vec<(&'static str, String)>,
    dil: ArayuzDili,
) -> Option<(&'static str, String)> {
    if haberler.len() < 2 {
        return haberler.pop();
    }
    let satirlar: Vec<_> = haberler.iter().map(|(b, m)| format!("{b}: {m}")).collect();
    let baslik = dil.metin("İşler bitti", "Jobs finished");
    Some((baslik, satirlar.join("\n")))
}

/// Bildirimin başlığı ve metni.
fn haber(is: &BitenIs, sekme: &str, dil: ArayuzDili) -> (&'static str, String) {
    let baslik = if is.claude {
        dil.metin("Claude sizi bekliyor", "Claude is waiting for you")
    } else {
        dil.metin("İş bitti", "Job finished")
    };
    // Kabuk sekmesinin başlığı komutu argümanlarıyla gösterebilir; bildirime girmez.
    let ad = match &is.program {
        Some(ad) => ad,
        None if is.claude => sekme.trim_start_matches(|c: char| !c.is_alphanumeric()),
        None => dil.metin("Komut", "Command"),
    };
    (baslik, format!("{ad} · {}", sure_metni(is.sure, dil)))
}

impl UcbirimUygulamasi {
    /// Biten uzun işleri toplar. Kullanıcı sekmeye bakıyorsa susar; Kilim öndeyse pencere içinde,
    /// değilse tepsiden ve görev çubuğundan haber verir.
    pub(crate) fn biten_isleri_bildir(&mut self, ctx: &Context) {
        let onde = ctx.input(|i| i.viewport().focused.unwrap_or(false));
        let etkin = self.sekmeler.get(self.etkin_sekme).map(|s| s.id);
        let mut bitenler = Vec::new();
        for sekme in self.sekmeler.iter().chain(&self.gizli_sekmeler) {
            let Some(kok) = &sekme.kok else { continue };
            let mut idler = Vec::new();
            kok.tum_id_ler(&mut idler);
            for bolme in idler.into_iter().filter_map(|id| kok.bul(id)) {
                if let Some(is) = bolme.biten_isi_al() {
                    if !(onde && etkin == Some(sekme.id)) {
                        bitenler.push((sekme.id, sekme.gorunen_baslik(), is));
                    }
                } else if let Some(kalan) = bolme.is_haberine_kalan() {
                    ctx.request_repaint_after(kalan + Duration::from_millis(20));
                }
            }
        }
        if !self.ayar.is_bildirimi {
            return;
        }
        let dil = self.ayar.arayuz_dili;
        let haberler = bitenler.iter().map(|(_, s, is)| haber(is, s, dil));
        let Some((baslik, metin)) = toplu_haber(haberler.collect(), dil) else {
            return;
        };
        if onde {
            self.bildir(format!("{baslik}: {metin}"));
            return;
        }
        if let Some(tepsi) = &self.tepsi {
            tepsi.balon(baslik, &metin);
            self.balon_sekmesi = bitenler.first().map(|(id, ..)| *id);
        }
        ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(
            egui::UserAttentionType::Informational,
        ));
    }

    /// Bildirime tıklandı: işin sekmesine geçer (gizliyse şeride alır) ve pencereyi öne getirir.
    pub(crate) fn balon_sekmesine_git(&mut self, ctx: &Context) {
        if let Some(id) = self.balon_sekmesi.take() {
            if let Some(i) = self.sekmeler.iter().position(|s| s.id == id) {
                self.etkin_sekme = i;
            } else if let Some(i) = self.gizli_sekmeler.iter().position(|s| s.id == id) {
                self.gizliyi_goster(i);
            }
        }
        self.pencereyi_goster(ctx);
    }
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn haber_metni_sureyi_ve_isi_soyler() {
        let is = |sn, claude, program: Option<&str>| BitenIs {
            sure: Duration::from_secs(sn),
            claude,
            program: program.map(Into::into),
        };
        let tr = ArayuzDili::Tr;
        assert_eq!(
            haber(&is(725, true, None), "✳ sekme işi", tr),
            ("Claude sizi bekliyor", "sekme işi · 12 dk 5 sn".into())
        );
        assert_eq!(
            haber(&is(3720, false, Some("cargo")), "pwsh", tr),
            ("İş bitti", "cargo · 1 sa 2 dk".into())
        );
        let adsiz = haber(&is(31, false, None), "cmd - x --token gizli", tr);
        assert_eq!(adsiz, ("İş bitti", "Komut · 31 sn".into()));
        let (_, ikisi) = toplu_haber(vec![adsiz, ("B", "b".into())], tr).unwrap();
        assert_eq!(ikisi, "İş bitti: Komut · 31 sn\nB: b");
        assert_eq!(sure_metni(Duration::from_secs(31), ArayuzDili::En), "31 s");
    }
}
