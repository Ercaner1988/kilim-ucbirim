//! Kapanan pencerenin sekmelerini ve Claude Code oturumlarını sonraki açılışta geri getirir.

use super::*;
use crate::claude_oturumu::{kimlik_gecerli, oturumlari_isle};
use std::sync::Arc;
use ucbirim_ayar::{KayitliBolme, KayitliDugum, KayitliPencere, KayitliSekme, SekmeDeposu};

/// Ani kapanışta (oturum kapatma, elektrik) en çok bu kadarlık değişiklik yitirilir.
const KAYIT_ARALIGI: Duration = Duration::from_secs(15);
/// İstemi görünmeyen kabuğa `claude --resume` en geç bu kadar sonra yazılır.
const ISTEM_BEKLEME: Duration = Duration::from_secs(5);

/// Sekmesine ilk geçişte sürdürülecek Claude oturumu; hepsi birden belleğe yüklenmesin.
pub(crate) struct UyuyanClaude {
    kimlik: String,
    ilk_gorulme: Option<Instant>,
}

#[derive(Default)]
pub(crate) struct SekmeHafizasi {
    depo: Option<Arc<SekmeDeposu>>,
    /// Henüz açılmamış kayıt: başka programın konsolu için açılan ya da tepside bekleyen pencerede
    /// kullanıcı pencereyi isteyene dek saklanır.
    bekleyen: Option<KayitliPencere>,
    uyuyanlar: std::collections::HashMap<u64, UyuyanClaude>,
    son_kayit: Option<Instant>,
    /// Son sekme kullanıcı kapattığı için değil, kabuğu bittiği için gitti. Windows kapanırken de
    /// böyle olur; o durumda diskteki kayıt korunur.
    pub(crate) cikisla_bosaldi: bool,
}

fn ayni_yol(a: &std::path::Path, b: &std::path::Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

impl UcbirimUygulamasi {
    /// Kapanan pencerenin sekmelerini geri açan ve kendi sekmelerini kaydeden pencere. Kaydı başka
    /// bir pencere tutuyorsa [`Self::yeni`] gibi davranır.
    pub fn hatirlayan(cc: &kilim_pencere::eframe::CreationContext<'_>) -> Self {
        let mut app = Self::kur(cc);
        app.kaydi_sahiplen(SekmeDeposu::ac());
        app.ilk_sekmeler(&cc.egui_ctx);
        app
    }

    fn kaydi_sahiplen(
        &mut self,
        sonuc: Result<Option<(SekmeDeposu, KayitliPencere)>, ucbirim_ayar::AyarHatasi>,
    ) {
        match sonuc {
            Ok(Some((depo, kayit))) => {
                self.hafiza.depo = Some(Arc::new(depo));
                if self.ayar.sekmeleri_geri_ac && !kayit.sekmeler.is_empty() {
                    self.hafiza.bekleyen = Some(kayit);
                }
            }
            Ok(None) => {}
            Err(e) => {
                let dil = self.ayar.arayuz_dili;
                let m = dil.metin("Sekme kaydı okunamadı", "Could not read the saved tabs");
                self.bildir(format!("{m}: {e}"));
            }
        }
    }

    pub(crate) fn bekleyen_kayit_var(&self) -> bool {
        self.hafiza.bekleyen.is_some()
    }

    /// Kayıtlı sekmeleri açar. İstenen dizin varsayılandan farklıysa ona da sekme açılır; hiç
    /// görünür sekme çıkmadıysa tek varsayılan sekme açılır.
    pub(crate) fn acilis_sekmeleri(&mut self, ctx: &Context, istenen: Option<PathBuf>) {
        let once = self.sekmeler.len();
        if let Some(kayit) = self.hafiza.bekleyen.take() {
            self.kayitlilari_ac(ctx, &kayit);
        }
        let acildi = self.sekmeler.len() > once;
        let varsayilan = self.ayar.etkin_baslangic_dizini();
        let ek = istenen.filter(|d| !acildi || !ayni_yol(d, &varsayilan));
        if !acildi || ek.is_some() {
            let profil = self.varsayilan_profil();
            self.yeni_sekme_ac(ctx, profil, ek.unwrap_or(varsayilan));
        }
    }

    fn kayitlilari_ac(&mut self, ctx: &Context, kayit: &KayitliPencere) {
        let once = self.sekmeler.len();
        for k in &kayit.sekmeler {
            let mut idler = Vec::new();
            let Some(kok) = self.dugum_kur(ctx, &k.kok, &mut idler) else {
                continue;
            };
            let Some(odakli_bolme) = idler.get(k.odak).or(idler.first()).copied() else {
                continue;
            };
            let Some(baslangic_kabugu) = kok.bul(odakli_bolme).map(|b| b.profil.clone()) else {
                continue;
            };
            let uyuyor = idler.iter().any(|i| self.hafiza.uyuyanlar.contains_key(i));
            let sekme = Sekme {
                id: self.sonraki_kimlik(),
                ozel_ad: k.ozel_ad.clone(),
                gecici_ad: k.baslik.clone().filter(|_| uyuyor),
                kok: Some(kok),
                odakli_bolme,
                baslangic_kabugu,
            };
            if k.gizli {
                self.gizli_sekmeler.push(sekme);
            } else {
                self.sekmeler.push(sekme);
            }
        }
        if self.sekmeler.len() > once {
            self.etkin_sekme = (once + kayit.etkin).min(self.sekmeler.len() - 1);
        }
        for ek in &kayit.ekler {
            let pencere = self.varsayilan_ek_pencere();
            self.pencereye_gec_ic(Some(pencere));
            self.kayitlilari_ac(ctx, ek);
            self.pencereye_gec_ic(None);
        }
    }

    fn dugum_kur(
        &mut self,
        ctx: &Context,
        dugum: &KayitliDugum,
        idler: &mut Vec<u64>,
    ) -> Option<BolmeDugumu> {
        match dugum {
            KayitliDugum::Yaprak(b) => {
                let mut profil = self
                    .profiller
                    .iter()
                    .find(|p| p.id == b.kabuk)
                    .cloned()
                    .unwrap_or_else(|| self.varsayilan_profil());
                // Kayıtlı dizin, profilin başlangıç dizininden önceliklidir.
                profil.baslangic_dizini = None;
                let dizin = if b.dizin.is_dir() {
                    b.dizin.clone()
                } else {
                    self.ayar.etkin_baslangic_dizini()
                };
                let oturum = self.yeni_oturum_kur(ctx, profil, dizin)?;
                if let Some(kimlik) = b.claude.clone().filter(|k| kimlik_gecerli(k)) {
                    let uyuyan = UyuyanClaude {
                        kimlik,
                        ilk_gorulme: None,
                    };
                    self.hafiza.uyuyanlar.insert(oturum.id, uyuyan);
                }
                idler.push(oturum.id);
                Some(BolmeDugumu::yaprak(oturum))
            }
            KayitliDugum::Bol {
                yatay,
                oran,
                ilk,
                ikinci,
            } => {
                let ilk = self.dugum_kur(ctx, ilk, idler);
                let ikinci = self.dugum_kur(ctx, ikinci, idler);
                match (ilk, ikinci) {
                    (Some(ilk), Some(ikinci)) => Some(BolmeDugumu::Bol {
                        yon: if *yatay {
                            BolmeYonu::Yatay
                        } else {
                            BolmeYonu::Dikey
                        },
                        oran: if oran.is_finite() {
                            oran.clamp(0.1, 0.9)
                        } else {
                            0.5
                        },
                        ilk: Box::new(ilk),
                        ikinci: Box::new(ikinci),
                    }),
                    (a, b) => a.or(b),
                }
            }
        }
    }

    /// Etkin sekmede uyuyan Claude oturumlarını, kabuk istemini gösterince sürdürür.
    pub(crate) fn uyuyan_claudelari_surdur(&mut self, ctx: &Context) {
        if self.hafiza.uyuyanlar.is_empty() {
            return;
        }
        let Some(sekme) = self.sekmeler.get_mut(self.etkin_sekme) else {
            return;
        };
        let Some(kok) = &sekme.kok else { return };
        let mut idler = Vec::new();
        kok.tum_id_ler(&mut idler);
        let mut kalan = false;
        for id in idler {
            let (Some(uyuyan), Some(bolme)) = (self.hafiza.uyuyanlar.get_mut(&id), kok.bul(id))
            else {
                continue;
            };
            let gorulme = *uyuyan.ilk_gorulme.get_or_insert_with(Instant::now);
            let istem_var = bolme.term.lock().grid().cursor.point.column.0 > 0;
            if istem_var || gorulme.elapsed() > ISTEM_BEKLEME {
                bolme.yazi_gonder(format!("claude --resume {}\r", uyuyan.kimlik).into_bytes());
                self.hafiza.uyuyanlar.remove(&id);
            } else {
                kalan = true;
            }
        }
        if kalan {
            ctx.request_repaint_after(Duration::from_millis(100));
        } else {
            sekme.gecici_ad = None;
        }
    }

    fn dugum_kaydi(&self, dugum: &BolmeDugumu, idler: &mut Vec<u64>) -> Option<KayitliDugum> {
        match dugum {
            BolmeDugumu::Yaprak { oturum, .. } => {
                // Başka programdan devralınan konsol yeniden kurulamaz: süreci bizim değil.
                let pid = oturum.kabuk_pid().filter(|_| !oturum.cikti_mi())?;
                idler.push(oturum.id);
                let uyuyan = self.hafiza.uyuyanlar.get(&oturum.id);
                Some(KayitliDugum::Yaprak(KayitliBolme {
                    kabuk: oturum.profil.id.clone(),
                    dizin: oturum.calisma_dizini(),
                    claude: uyuyan.map(|u| u.kimlik.clone()),
                    pid: uyuyan.is_none().then_some(pid),
                }))
            }
            BolmeDugumu::Bol {
                yon,
                oran,
                ilk,
                ikinci,
            } => {
                let ilk = self.dugum_kaydi(ilk, idler);
                let ikinci = self.dugum_kaydi(ikinci, idler);
                match (ilk, ikinci) {
                    (Some(ilk), Some(ikinci)) => Some(KayitliDugum::Bol {
                        yatay: *yon == BolmeYonu::Yatay,
                        oran: *oran,
                        ilk: Box::new(ilk),
                        ikinci: Box::new(ikinci),
                    }),
                    (a, b) => a.or(b),
                }
            }
        }
    }

    /// Açılmamış kayıt ile açık sekmelerin birleşimi; Claude oturumları henüz işlenmemiştir.
    fn pencere_kaydi(&self, gizliler: bool) -> KayitliPencere {
        let mut kayit = self.hafiza.bekleyen.clone().unwrap_or_default();
        let gizli = if gizliler {
            &self.gizli_sekmeler[..]
        } else {
            &[]
        };
        self.sekmeleri_isle(&mut kayit, &self.sekmeler, self.etkin_sekme, gizli);
        for (_, ic) in self.oteki_pencereler() {
            let mut ek = KayitliPencere::default();
            self.sekmeleri_isle(&mut ek, &ic.sekmeler, ic.etkin_sekme, &[]);
            if !ek.sekmeler.is_empty() {
                kayit.ekler.push(ek);
            }
        }
        // Ana pencere kapatılmış, ek pencere sürüyorsa sonraki açılışta ana pencere o olur.
        if kayit.sekmeler.iter().all(|s| s.gizli) && !kayit.ekler.is_empty() {
            let ilk = kayit.ekler.remove(0);
            kayit.etkin = ilk.etkin;
            kayit.sekmeler.splice(0..0, ilk.sekmeler);
        }
        kayit
    }

    fn sekmeleri_isle(
        &self,
        kayit: &mut KayitliPencere,
        sekmeler: &[Sekme],
        etkin: usize,
        gizli: &[Sekme],
    ) {
        let mut gorunur = kayit.sekmeler.iter().filter(|s| !s.gizli).count();
        let hepsi = sekmeler.iter().enumerate().map(|(i, s)| (Some(i), s));
        for (sira, sekme) in hepsi.chain(gizli.iter().map(|s| (None, s))) {
            let mut idler = Vec::new();
            let Some(kok) = sekme
                .kok
                .as_ref()
                .and_then(|k| self.dugum_kaydi(k, &mut idler))
            else {
                continue;
            };
            if sira == Some(etkin) {
                kayit.etkin = gorunur;
            }
            gorunur += usize::from(sira.is_some());
            let odak = idler.iter().position(|i| *i == sekme.odakli_bolme);
            kayit.sekmeler.push(KayitliSekme {
                ozel_ad: sekme.ozel_ad.clone(),
                baslik: Some(sekme.gorunen_baslik()),
                gizli: sira.is_none(),
                odak: odak.unwrap_or(0),
                kok,
            });
        }
    }

    /// Sekmeleri arada bir arka planda kaydeder; ani kapanışta da geri gelsinler.
    pub(crate) fn sekmeleri_ara_kaydet(&mut self) {
        let Some(depo) = &self.hafiza.depo else {
            return;
        };
        let erken = self
            .hafiza
            .son_kayit
            .is_some_and(|t| t.elapsed() < KAYIT_ARALIGI);
        // İkinci sahip varsa önceki yazım sürüyordur.
        let bos = self.sekmeler.is_empty() && !self.baska_pencerede_sekme_var();
        if erken || bos || Arc::strong_count(depo) > 1 {
            return;
        }
        let depo = Arc::clone(depo);
        let mut kayit = self.yazilacak_kayit();
        self.hafiza.son_kayit = Some(Instant::now());
        std::thread::spawn(move || {
            oturumlari_isle(&mut kayit);
            if let Err(e) = depo.yaz(&kayit, false) {
                eprintln!("sekmeler kaydedilemedi: {e}");
            }
        });
    }

    /// Ayar kapalıysa boş kayıt: eski sekmeler dosyada da kalmasın.
    fn yazilacak_kayit(&self) -> KayitliPencere {
        if self.ayar.sekmeleri_geri_ac {
            self.pencere_kaydi(true)
        } else {
            KayitliPencere::default()
        }
    }

    /// Uygulama kapanıyor: sekmeler kapatılmadan önce son kaydı yazar.
    pub(crate) fn sekmeleri_son_kaydet(&mut self) {
        let Some(depo) = &self.hafiza.depo else {
            return;
        };
        if self.sekmeler.is_empty() && self.hafiza.cikisla_bosaldi {
            depo.bitir();
            return;
        }
        let mut kayit = self.yazilacak_kayit();
        oturumlari_isle(&mut kayit);
        if let Err(e) = depo.yaz(&kayit, true) {
            eprintln!("sekmeler kaydedilemedi: {e}");
        }
    }

    /// Pencere kapanıyor ama gizli konsollar tepside sürüyor: görünür sekmeler, pencere yeniden
    /// istenince açılmak üzere saklanır.
    pub(crate) fn gorunen_sekmeleri_beklet(&mut self) {
        if self.hafiza.depo.is_none() || !self.ayar.sekmeleri_geri_ac {
            return;
        }
        let mut kayit = self.pencere_kaydi(false);
        oturumlari_isle(&mut kayit);
        self.hafiza.bekleyen = (!kayit.sekmeler.is_empty()).then_some(kayit);
    }
}

#[cfg(test)]
#[cfg(windows)]
mod sinama {
    use super::*;

    const KIMLIK: &str = "0a1b2c3d-0000-4000-8000-123456789abc";

    fn bos_uygulama(ctx: &Context) -> UcbirimUygulamasi {
        let cc = kilim_pencere::eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = UcbirimUygulamasi::yeni(&cc);
        app.tum_sekmeleri_kapat();
        app.profiller = kurulu_kabuklari_algila(&[], Some("cmd"));
        app
    }

    fn yaprak(dizin: PathBuf, claude: Option<&str>) -> KayitliDugum {
        KayitliDugum::Yaprak(KayitliBolme {
            kabuk: "cmd".into(),
            dizin,
            claude: claude.map(Into::into),
            pid: None,
        })
    }

    fn sekme(ad: &str, kok: KayitliDugum) -> KayitliSekme {
        KayitliSekme {
            ozel_ad: None,
            baslik: Some(ad.into()),
            gizli: false,
            odak: 0,
            kok,
        }
    }

    fn ornek() -> KayitliPencere {
        let gecici = std::env::temp_dir();
        let baska = std::env::current_dir().unwrap();
        let mut bolunmus = sekme(
            "bölünmüş",
            KayitliDugum::Bol {
                yatay: true,
                oran: 0.25,
                ilk: Box::new(yaprak(gecici.clone(), None)),
                ikinci: Box::new(yaprak(baska, None)),
            },
        );
        bolunmus.odak = 1;
        bolunmus.ozel_ad = Some("iş".into());
        let mut gizli = sekme("gizli", yaprak(gecici.clone(), None));
        gizli.gizli = true;
        KayitliPencere {
            etkin: 0,
            sekmeler: vec![
                bolunmus,
                sekme("sohbet", yaprak(gecici, Some(KIMLIK))),
                gizli,
            ],
            ekler: Vec::new(),
        }
    }

    /// Süreç numarası ve kabuğun verdiği başlık her açılışta değişir.
    fn sade(mut k: KayitliPencere) -> KayitliPencere {
        let ekler = k.ekler.iter_mut().flat_map(|e| &mut e.sekmeler);
        for s in k.sekmeler.iter_mut().chain(ekler) {
            s.baslik = None;
            s.kok.her_bolmede(&mut |b| b.pid = None);
        }
        k
    }

    #[test]
    fn sekmeler_bolmeler_ve_uyuyan_claude_geri_gelir_ve_yeniden_kaydedilir() {
        let ctx = Context::default();
        let mut app = bos_uygulama(&ctx);
        app.hafiza.bekleyen = Some(ornek());
        app.acilis_sekmeleri(&ctx, Some(app.ayar.etkin_baslangic_dizini()));

        assert_eq!((app.sekmeler.len(), app.gizli_sekmeler.len()), (2, 1));
        assert_eq!(app.etkin_sekme, 0);
        assert_eq!(app.etkin_dizin(), std::env::current_dir().unwrap());
        assert_eq!(app.sekmeler[1].gorunen_baslik(), "sohbet");
        assert_eq!(sade(app.pencere_kaydi(true)), sade(ornek()));

        // Başka sekme etkinken Claude başlamaz; sekmesine geçilince komut kabuğa yazılır.
        app.uyuyan_claudelari_surdur(&ctx);
        assert_eq!(app.hafiza.uyuyanlar.len(), 1);
        app.etkin_sekme = 1;
        let bas = Instant::now();
        while !app.hafiza.uyuyanlar.is_empty() && bas.elapsed() < Duration::from_secs(10) {
            app.uyuyan_claudelari_surdur(&ctx);
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(app.hafiza.uyuyanlar.is_empty());
        assert_ne!(app.sekmeler[1].gorunen_baslik(), "sohbet");
        app.tum_sekmeleri_kapat();
    }

    #[test]
    fn ek_pencereler_geri_gelir_ve_ana_pencere_kapaliysa_yerine_gecer() {
        let ctx = Context::default();
        let mut app = bos_uygulama(&ctx);
        let mut kayit = ornek();
        kayit.ekler = vec![KayitliPencere {
            sekmeler: vec![sekme("öteki", yaprak(std::env::temp_dir(), None))],
            ..Default::default()
        }];
        app.hafiza.bekleyen = Some(kayit.clone());
        app.acilis_sekmeleri(&ctx, None);
        assert_eq!((app.sekmeler.len(), app.ek_pencereler.len()), (2, 1));
        assert_eq!(sade(app.pencere_kaydi(true)), sade(kayit.clone()));

        app.pencerenin_sekmelerini_kapat();
        let kalan = app.pencere_kaydi(true);
        assert!(kalan.ekler.is_empty());
        assert_eq!(kalan.sekmeler.len(), 2);
        assert!(!kalan.sekmeler[0].gizli && kalan.sekmeler[1].gizli);
        app.tum_sekmeleri_kapat();
    }

    #[test]
    fn farkli_dizin_istegi_ek_sekme_acar_ve_kayit_yoksa_tek_sekme_acilir() {
        let ctx = Context::default();
        let mut app = bos_uygulama(&ctx);
        app.acilis_sekmeleri(&ctx, None);
        assert_eq!(app.sekmeler.len(), 1);
        app.tum_sekmeleri_kapat();

        app.hafiza.bekleyen = Some(ornek());
        let istenen = std::env::temp_dir();
        app.acilis_sekmeleri(&ctx, Some(istenen.clone()));
        assert_eq!(app.sekmeler.len(), 3);
        assert_eq!(app.etkin_sekme, 2);
        assert_eq!(app.etkin_dizin(), istenen);
        app.tum_sekmeleri_kapat();
    }
}
