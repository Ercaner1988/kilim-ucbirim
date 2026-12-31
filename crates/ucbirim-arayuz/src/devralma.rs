//! Windows varsayılan uçbirim devri: COM'dan gelen konsolları sekme olarak açar.

use crate::{SekmeYeri, UcbirimUygulamasi};
use egui::{Context, UserAttentionType, ViewportCommand, ViewportId};
use std::path::Path;
use std::time::{Duration, Instant};
use ucbirim_ayar::UygulamaSekmesi;
use ucbirim_cekirdek::{BolmeOturumu, pencere_boyutu};

/// `-Embedding` ile açılınca ilk devralma için boş pencerenin kapanmadan bekleyeceği süre.
pub(crate) const ILK_DEVRALMA_BEKLEME: Duration = Duration::from_secs(10);

/// Süreç COM tarafından devralma için mi başlatıldı?
pub(crate) fn gomulu_baslatildi() -> bool {
    ucbirim_devralma::gomulu_baslatma_mi(std::env::args_os())
}

/// COM devri geldiğinde arayüzü uyandırır.
pub(crate) fn uyandirici_kur(ctx: &Context) {
    let c = ctx.clone();
    ucbirim_devralma::uyandirici_kur(Box::new(move || c.request_repaint()));
}

/// Konsol başlığından sekme adı: `C:\WINDOWS\system32\cmd.exe` → `cmd`.
fn sekme_adi(baslik: &str) -> Option<String> {
    let ad = Path::new(baslik.trim().trim_matches('"'))
        .file_stem()?
        .to_string_lossy();
    (!ad.is_empty()).then(|| ad.into_owned())
}

impl UcbirimUygulamasi {
    /// Kuyruktaki devralmaları yeni sekmelerde açar.
    pub(crate) fn devralmalari_ac(&mut self, ctx: &Context) {
        let istekler = ucbirim_devralma::bekleyenleri_al();
        if istekler.is_empty() {
            return;
        }
        let ilk_pencere = self.devralma_bekleme.take().is_some();
        let goster = istekler.iter().any(|i| i.goster);
        // Tepsi yoksa gizli açılan konsola ulaşacak pencere de kalmayabilir: o zaman sekme olsun.
        let yer = match self.ayar.uygulama_sekmesi {
            UygulamaSekmesi::OneGecir => SekmeYeri::Onde,
            UygulamaSekmesi::Gizli if !ilk_pencere || self.tepsi_var() => SekmeYeri::Gizli,
            UygulamaSekmesi::Gizli | UygulamaSekmesi::ArkaPlanda => SekmeYeri::Arkada,
        };
        for istek in istekler {
            let mut profil = self.varsayilan_profil();
            if let Some(ad) = sekme_adi(&istek.baslik) {
                profil.ad = ad;
            }
            let id = self.sonraki_kimlik();
            match BolmeOturumu::hazir_pty(
                id,
                profil.clone(),
                self.ayar.etkin_baslangic_dizini(),
                pencere_boyutu(100, 30, 8.0, 17.0),
                self.ayar.kaydirma_gecmisi,
                ctx.clone(),
                istek.pty,
            ) {
                Ok(oturum) => self.sekme_ekle(oturum, profil, yer),
                Err(e) => eprintln!("devralınan konsol açılamadı: {e}"),
            }
        }
        if yer == SekmeYeri::Gizli {
            // Kullanıcı gizli istedi: ne öne gel ne de görev çubuğunda yanıp sön.
            if ilk_pencere {
                self.pencereyi_gizle(ctx);
            }
        } else if ilk_pencere && goster {
            // COM ile başlatılan pencere simge durumunda açılabiliyor: aç ve öne getir.
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        } else if self.gizlenen.contains(&ViewportId::ROOT) && self.baska_pencerede_sekme_var() {
            // Ana pencere yalnız ek pencereler sürdüğü için gizli duruyordu.
            self.pencereyi_one_al(ctx, ViewportId::ROOT);
        } else {
            // Çalışan pencereye sekme eklendi: odağı çalma, görev çubuğunda haber ver.
            ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(
                UserAttentionType::Informational,
            ));
        }
    }

    /// Tek pencere: öteki Kilim açılışlarının istediği sekmeleri bu pencerede, bu pencerenin
    /// yetkisiyle açar ve pencereyi öne getirir.
    pub(crate) fn istenen_sekmeleri_ac(&mut self, ctx: &Context) {
        let istekler = ucbirim_devralma::tekil::sekme_isteklerini_al();
        if istekler.is_empty() {
            return;
        }
        for dizin in istekler {
            if self.bekleyen_kayit_var() {
                self.acilis_sekmeleri(ctx, dizin);
                continue;
            }
            let profil = self.varsayilan_profil();
            let dizin = dizin.unwrap_or_else(|| self.ayar.etkin_baslangic_dizini());
            self.yeni_sekme_ac(ctx, profil, dizin);
        }
        self.pencereyi_goster(ctx);
    }

    /// İlk devralma beklenirken boş pencere kapanmamalı.
    pub(crate) fn devralma_bekleniyor(&self) -> bool {
        self.devralma_bekleme.is_some_and(|t| Instant::now() < t)
    }
}

#[cfg(test)]
mod sinama {
    use super::sekme_adi;

    #[test]
    fn baslik_sekme_adina_doner() {
        assert_eq!(
            sekme_adi(r"C:\WINDOWS\system32\cmd.exe").as_deref(),
            Some("cmd")
        );
        assert_eq!(
            sekme_adi(r#""C:\Program Files\x\a b.exe""#).as_deref(),
            Some("a b")
        );
        assert_eq!(sekme_adi("   "), None);
    }
}
