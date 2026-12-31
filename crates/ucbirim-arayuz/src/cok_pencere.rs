//! Birden çok pencere: sekmeler pencereler arasında, oturumları durmadan taşınır.
//!
//! Bütün pencereler aynı süreçtedir. Uygulamanın kodu hep [`UcbirimUygulamasi`] alanlarındaki
//! pencereyle çalışır; ek pencere çizilirken onun [`PencereIci`] durumu bu alanlarla takas edilir.
//! Takas sürerken ek pencerenin yerinde ana pencerenin durumu bekler. Böylece `ek_pencereler`
//! her an, o sırada çizilmeyen bütün pencereleri tutar.

use super::*;
use egui::{Pos2, Rect, Vec2, ViewportId, pos2};

const EK_PENCERE_BOYUTU: Vec2 = vec2(1000.0, 640.0);
/// Sekme şeridin bu kadar altına bırakılırsa ayrı pencere olur; küçük el kaymaları sayılmaz.
const KOPARMA_PAYI: f32 = 60.0;
const TASINAN_BOYUTU: Vec2 = vec2(224.0, 56.0);

/// İmleçte gezen sekme. Pencerelerin dışında da görünsün diye kendi küçük penceresinde çizilir.
pub(crate) struct TasinanSekme {
    baslik: String,
    tur: ucbirim_cekirdek::KabukTuru,
    /// İmlecin yeri (mantıksal px, ekran düzleminde).
    imlec: Pos2,
}

macro_rules! pencere_ici {
    ($($alan:ident: $tur:ty),* $(,)?) => {
        /// Her pencerenin kendine ait durumu.
        #[derive(Default)]
        pub(crate) struct PencereIci { $(pub(crate) $alan: $tur),* }

        impl UcbirimUygulamasi {
            fn takas(&mut self, i: usize) {
                let ic = &mut self.ek_pencereler[i].ic;
                $(std::mem::swap(&mut self.$alan, &mut ic.$alan);)*
            }
        }
    };
}

pencere_ici! {
    sekmeler: Vec<Sekme>,
    etkin_sekme: usize,
    imlec: ImlecDurumu,
    suruklenen_sekme: Option<usize>,
    sekme_ortalari: Vec<f32>,
    yer_imleri_acik: bool,
    yer_imleri_mesaj: Option<String>,
    yapistirma_onayi: Option<(u64, YapistirmaAnalizi)>,
    ayarlar_acik: bool,
    palet_acik: bool,
    palet_sorgu: String,
    hakkinda_acik: bool,
    arama_acik: bool,
    arama_sorgu: String,
    arama_eslesmeleri: Vec<Match>,
    arama_etkin_idx: usize,
    yeniden_adlandir_idx: Option<usize>,
    yeniden_adlandir_tampon: String,
    onceki_modal_acik: bool,
    yazma: YazmaSatiri,
    bekleyen_enter: Option<(u64, Instant)>,
    bildirim: Option<(String, Instant)>,
}

pub(crate) struct EkPencereDurumu {
    pub(crate) tanim: EkPencere,
    pub(crate) ic: PencereIci,
}

/// Pencerenin istemci alanı, bütün ekranların ortak piksel düzleminde.
fn piksel_alani(ctx: &Context, id: ViewportId) -> Option<Rect> {
    // `input` içinden egui'ye dönülmez: kilit iç içe alınır, o sırada yazan varsa arayüz donar.
    let yakinlik = ctx.zoom_factor();
    ctx.input(|i| {
        let bilgi = i.raw.viewports.get(&id)?;
        let olcek = bilgi.native_pixels_per_point? * yakinlik;
        Some(bilgi.inner_rect? * olcek)
    })
}

/// Bırakılan sekmenin gideceği yer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BirakmaHedefi {
    Yok,
    /// Ayrı pencere; içerik alanının köşesi (mantıksal px).
    Yeni(Pos2),
    /// Var olan pencere ve onun içindeki yatay konum.
    Pencere(ViewportId, f32),
}

impl UcbirimUygulamasi {
    /// Sonraki işlemler bu pencerenin durumuyla yapılır; pencere yoksa ana pencerede kalınır.
    pub(crate) fn pencereye_gec_ic(&mut self, kimlik: Option<ViewportId>) -> bool {
        if let Some(i) = self.cizilen.take() {
            self.takas(i);
        }
        let Some(k) = kimlik else { return true };
        let Some(i) = self.ek_pencereler.iter().position(|p| p.tanim.kimlik == k) else {
            return false;
        };
        self.takas(i);
        self.cizilen = Some(i);
        true
    }

    pub(crate) fn ek_pencere_ciziliyor(&self) -> bool {
        self.cizilen.is_some()
    }

    /// Alanlarda durumu bulunan pencere.
    fn bu_pencere(&self) -> ViewportId {
        self.cizilen
            .map_or(ViewportId::ROOT, |i| self.ek_pencereler[i].tanim.kimlik)
    }

    /// Bütün pencerelerin sekmeleri, bulundukları pencereyle. Gizli sekmeler ana penceredendir.
    pub(crate) fn pencereli_sekmeler(&self) -> impl Iterator<Item = (ViewportId, &Sekme)> {
        let burasi = self.bu_pencere();
        let kendi = self.sekmeler.iter().map(move |s| (burasi, s));
        let gizli = self.gizli_sekmeler.iter().map(|s| (ViewportId::ROOT, s));
        let oteki = self
            .oteki_pencereler()
            .flat_map(|(k, ic)| ic.sekmeler.iter().map(move |s| (k, s)));
        kendi.chain(gizli).chain(oteki)
    }

    /// Klavye odağı Kilim'deyse hangi pencerede ve orada hangi sekmeye bakılıyor?
    pub(crate) fn odakli_pencere(&self) -> Option<(ViewportId, Option<u64>)> {
        let k = self.odakli?;
        let sekme = if k == self.bu_pencere() {
            self.sekmeler.get(self.etkin_sekme)
        } else {
            self.oteki_pencereler()
                .find(|(o, _)| *o == k)
                .and_then(|(_, ic)| ic.sekmeler.get(ic.etkin_sekme))
        };
        Some((k, sekme.map(|s| s.id)))
    }

    pub(crate) fn pencereyi_one_al(&mut self, ctx: &Context, pencere: ViewportId) {
        self.gizlenen.remove(&pencere);
        for komut in [
            ViewportCommand::Visible(true),
            ViewportCommand::Minimized(false),
            ViewportCommand::Focus,
        ] {
            ctx.send_viewport_cmd_to(pencere, komut);
        }
    }

    /// Ana pencere görünmüyorsa kabuk çıktısı görünen bir ek pencereyi uyandırsın.
    pub(crate) fn uyandirmayi_yonelt(&self, ctx: &Context) {
        let gorunur = |k: &ViewportId| {
            let kucuk = ctx.input(|i| i.raw.viewports.get(k).and_then(|v| v.minimized));
            !self.gizlenen.contains(k) && kucuk != Some(true)
        };
        let hedef = std::iter::once(ViewportId::ROOT)
            .chain(self.ek_pencereler.iter().map(|p| p.tanim.kimlik))
            .find(gorunur);
        ucbirim_cekirdek::uyandirma_hedefi_yaz(ctx, hedef.unwrap_or(ViewportId::ROOT));
    }

    /// Her ek pencereyi sırayla etkin kılıp `f`'yi çalıştırır.
    pub(crate) fn ek_pencerelerde(&mut self, mut f: impl FnMut(&mut Self)) {
        for i in 0..self.ek_pencereler.len() {
            self.pencereye_gec_ic(Some(self.ek_pencereler[i].tanim.kimlik));
            f(self);
        }
        self.pencereye_gec_ic(None);
    }

    /// Şu an çizilenden başka bir pencerede sekme var mı?
    pub(crate) fn baska_pencerede_sekme_var(&self) -> bool {
        self.ek_pencereler.iter().any(|p| !p.ic.sekmeler.is_empty())
    }

    /// Çizilmeyen pencerelerin kimliği ve durumu; ana pencere çizilmiyorsa o da içindedir.
    pub(crate) fn oteki_pencereler(&self) -> impl Iterator<Item = (ViewportId, &PencereIci)> {
        self.ek_pencereler.iter().enumerate().map(|(i, p)| {
            let ana = self.cizilen == Some(i);
            let kimlik = if ana {
                ViewportId::ROOT
            } else {
                p.tanim.kimlik
            };
            (kimlik, &p.ic)
        })
    }

    pub(crate) fn oteki_pencere(&mut self, kimlik: ViewportId) -> Option<&mut PencereIci> {
        let i = if kimlik == ViewportId::ROOT {
            self.cizilen?
        } else {
            self.ek_pencereler
                .iter()
                .position(|p| p.tanim.kimlik == kimlik)
                .filter(|i| self.cizilen != Some(*i))?
        };
        Some(&mut self.ek_pencereler[i].ic)
    }

    /// Sağ tık menüsünde gösterilecek öteki pencereler: kimlik ve etkin sekmesinin başlığı.
    pub(crate) fn tasima_hedefleri(&self) -> Vec<(ViewportId, String)> {
        self.oteki_pencereler()
            .filter_map(|(k, ic)| Some((k, ic.sekmeler.get(ic.etkin_sekme)?.gorunen_baslik())))
            .collect()
    }

    pub(crate) fn ek_pencere_ekle(&mut self, konum: Option<Pos2>, boyut: Vec2) -> ViewportId {
        self.son_pencere_no += 1;
        let no = self.son_pencere_no;
        let kimlik = ViewportId::from_hash_of(("kilim-ucbirim-pencere", no));
        self.ek_pencereler.push(EkPencereDurumu {
            tanim: EkPencere {
                kimlik,
                baslik: format!("Kilim Uçbirim {no}"),
                konum,
                boyut,
            },
            ic: PencereIci::default(),
        });
        kimlik
    }

    /// Kayıttan geri açılan ek pencere.
    pub(crate) fn varsayilan_ek_pencere(&mut self) -> ViewportId {
        self.ek_pencere_ekle(None, EK_PENCERE_BOYUTU)
    }

    /// Sekmesi kalmayan ek pencereleri kaldırır; pencere sonraki çizimde yok olur.
    pub(crate) fn bos_pencereleri_kaldir(&mut self) {
        let gizlenen = &mut self.gizlenen;
        self.ek_pencereler.retain(|p| {
            let kalsin = !p.ic.sekmeler.is_empty();
            if !kalsin {
                gizlenen.remove(&p.tanim.kimlik);
            }
            kalsin
        });
    }

    /// Çizilen pencerenin sekmesini başka pencereye taşır. Oturum durmaz, geçmişi korunur.
    fn sekmeyi_tasi(&mut self, ctx: &Context, idx: usize, hedef: ViewportId, sira: usize) {
        if idx >= self.sekmeler.len() || self.oteki_pencere(hedef).is_none() {
            return;
        }
        let sekme = self.sekmeler.remove(idx);
        if self.etkin_sekme > idx || self.etkin_sekme >= self.sekmeler.len() {
            self.etkin_sekme = self.etkin_sekme.saturating_sub(1);
        }
        if let Some(ic) = self.oteki_pencere(hedef) {
            let sira = sira.min(ic.sekmeler.len());
            ic.sekmeler.insert(sira, sekme);
            ic.etkin_sekme = sira;
        }
        self.pencereyi_one_al(ctx, hedef);
        self.sekme_kalmadiysa(ctx);
        ctx.request_repaint_of(ViewportId::ROOT);
    }

    /// Menüden ya da kısayoldan taşıma; `hedef` yoksa yeni pencere açılır.
    pub(crate) fn sekmeyi_pencereye_al(
        &mut self,
        ctx: &Context,
        idx: usize,
        hedef: Option<ViewportId>,
    ) {
        if let Some(hedef) = hedef {
            self.sekmeyi_tasi(ctx, idx, hedef, usize::MAX);
        } else if self.sekmeler.len() > 1 {
            let kose = ctx.input(|i| i.viewport().outer_rect.map(|r| r.min + vec2(48.0, 48.0)));
            self.sekmeyi_kopar(ctx, idx, kose);
        }
    }

    fn sekmeyi_kopar(&mut self, ctx: &Context, idx: usize, konum: Option<Pos2>) {
        let boyut = ctx.input(|i| {
            let bilgi = i.viewport();
            // Büyütülmüş pencerenin boyu yeni pencereye fazla gelir.
            let olagan = !bilgi.maximized.unwrap_or(false);
            bilgi.inner_rect.filter(|_| olagan).map(|r| r.size())
        });
        let yeni = self.ek_pencere_ekle(konum, boyut.unwrap_or(EK_PENCERE_BOYUTU));
        self.sekmeyi_tasi(ctx, idx, yeni, 0);
    }

    /// Pencerelerin öne geliş sırası; üst üste binen pencerelerden öndekini seçmek için.
    pub(crate) fn odagi_izle(&mut self, ctx: &Context) {
        self.odakli = ctx.input(|i| {
            let mut hepsi = i.raw.viewports.iter();
            hepsi
                .find(|(_, v)| v.focused == Some(true))
                .map(|(k, _)| *k)
        });
        if let Some(o) = self.odakli
            && self.odak_sirasi.first() != Some(&o)
        {
            self.odak_sirasi.retain(|v| *v != o);
            self.odak_sirasi.insert(0, o);
        }
    }

    fn birakma_hedefi(&self, ctx: &Context, nokta: Pos2, serit_alti: f32) -> BirakmaHedefi {
        let (burasi, olcek) = (ctx.viewport_id(), ctx.pixels_per_point());
        let Some(kendi) = piksel_alani(ctx, burasi) else {
            return BirakmaHedefi::Yok;
        };
        let piksel = kendi.min + nokta.to_vec2() * olcek;
        let mut adaylar: Vec<_> = self
            .oteki_pencereler()
            .filter(|(k, ic)| !ic.sekmeler.is_empty() && !self.gizlenen.contains(k))
            .filter_map(|(k, _)| Some((k, piksel_alani(ctx, k)?)))
            .collect();
        adaylar.sort_by_key(|(k, _)| self.odak_sirasi.iter().position(|o| o == k).unwrap_or(99));
        hedef_sec(
            piksel,
            kendi,
            nokta.y > serit_alti + KOPARMA_PAYI,
            self.sekmeler.len() > 1,
            olcek,
            &adaylar,
        )
    }

    /// Şeritteki sürüklemeyi izler. `onceki` bu kare çizilmeden önce sürüklenen sekmedir; şerit onu
    /// düğme bırakılınca boşaltır.
    pub(crate) fn suruklemeyi_isle(
        &mut self,
        ctx: &Context,
        onceki: Option<usize>,
        serit_alti: f32,
    ) {
        if self.suruklenen_sekme.is_none() && onceki.is_none() {
            return;
        }
        let burasi = ctx.viewport_id();
        let hedef = ctx
            .input(|i| i.pointer.latest_pos())
            .map(|n| self.birakma_hedefi(ctx, n, serit_alti));
        // İmleç pencere dışındayken konumu yitirilebilir: son bilinen hedef geçerli kalır.
        let hedef = hedef.or(self.birakma.map(|(_, h)| h));
        if let Some(idx) = self.suruklenen_sekme {
            self.birakma = hedef.map(|h| (burasi, h));
            self.tasinani_guncelle(ctx, idx);
        } else if let Some(idx) = onceki {
            self.birakma = None;
            self.tasinan = None;
            self.sekmeyi_birak(ctx, idx, hedef.unwrap_or(BirakmaHedefi::Yok));
            ctx.request_repaint_of(ViewportId::ROOT);
        }
    }

    fn tasinani_guncelle(&mut self, ctx: &Context, idx: usize) {
        let (Some(sekme), Some(kendi), Some(nokta)) = (
            self.sekmeler.get(idx),
            piksel_alani(ctx, ctx.viewport_id()),
            ctx.input(|i| i.pointer.latest_pos()),
        ) else {
            return;
        };
        let imlec = kendi.min / ctx.pixels_per_point() + nokta.to_vec2();
        if self.tasinan.as_ref().is_none_or(|t| t.imlec != imlec) {
            ctx.request_repaint_of(ViewportId::ROOT);
        }
        self.tasinan = Some(TasinanSekme {
            baslik: sekme.gorunen_baslik(),
            tur: sekme.etkin_kabuk_turu(),
            imlec,
        });
    }

    /// Tutulan sekmeyi imlecin yanında gösterir. Ana pencere çizilirken çağrılır.
    fn tasinan_sekmeyi_goster(&mut self, ctx: &Context, palet: &TasarimPaleti) {
        // Sürüklemenin başladığı pencere kapandıysa düğmenin bırakıldığı oradan öğrenilemez.
        let suruyor = self.birakma.is_some_and(|(k, _)| {
            k == ViewportId::ROOT || self.ek_pencereler.iter().any(|p| p.tanim.kimlik == k)
        });
        if !suruyor {
            self.birakma = None;
            self.tasinan = None;
        }
        let (Some(t), Some((_, hedef))) = (&self.tasinan, self.birakma) else {
            return;
        };
        let dil = self.ayar.arayuz_dili;
        let sonuc = match hedef {
            BirakmaHedefi::Yok => dil.metin("Bu pencerede kalır", "Stays in this window"),
            BirakmaHedefi::Yeni(_) => dil.metin("Yeni pencere olur", "Opens a new window"),
            BirakmaHedefi::Pencere(..) => dil.metin("Bu pencereye geçer", "Moves to this window"),
        };
        let mut pencere = egui::ViewportBuilder::default()
            .with_title("Kilim Uçbirim: taşınan sekme")
            .with_position(t.imlec + vec2(12.0, 14.0))
            .with_inner_size(TASINAN_BOYUTU)
            .with_decorations(false)
            .with_resizable(false)
            .with_has_shadow(false)
            .with_taskbar(false)
            .with_active(false)
            .with_mouse_passthrough(true)
            .with_always_on_top();
        if cfg!(windows) {
            pencere = pencere.with_drag_and_drop(false);
        }
        let kimlik = ViewportId::from_hash_of("kilim-ucbirim-tasinan");
        ctx.show_viewport_immediate(kimlik, pencere, |ui, _| {
            let kenarlik = self.ayar.sekme_kenarlik_rengi;
            sekme_cubugu::tasinan_sekmeyi_ciz(ui, &t.baslik, t.tur, sonuc, kenarlik, palet);
        });
    }

    fn sekmeyi_birak(&mut self, ctx: &Context, idx: usize, hedef: BirakmaHedefi) {
        match hedef {
            BirakmaHedefi::Yok => {}
            BirakmaHedefi::Yeni(konum) => self.sekmeyi_kopar(ctx, idx, Some(konum)),
            BirakmaHedefi::Pencere(kimlik, piksel_x) => {
                let olcek = ctx
                    .input(|i| i.raw.viewports.get(&kimlik)?.native_pixels_per_point)
                    .unwrap_or(1.0)
                    * ctx.zoom_factor();
                let sira = self.oteki_pencere(kimlik).map_or(0, |ic| {
                    let x = piksel_x / olcek;
                    ic.sekme_ortalari.iter().filter(|o| **o < x).count()
                });
                self.sekmeyi_tasi(ctx, idx, kimlik, sira);
            }
        }
    }

    /// Sürüklenen sekmeyi imleçte gösterir, gideceği pencereyi çerçeveler.
    pub(crate) fn birakma_isaretini_ciz(&mut self, ctx: &Context, palet: &TasarimPaleti) {
        let burasi = ctx.viewport_id();
        if burasi == ViewportId::ROOT {
            self.tasinan_sekmeyi_goster(ctx, palet);
        }
        let Some((_, BirakmaHedefi::Pencere(hedef, _))) = self.birakma else {
            return;
        };
        if hedef != burasi {
            return;
        }
        let boya = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::unique("ucbirim-birakma"),
        ));
        let cizgi = egui::Stroke::new(4.0, palet.vurgu);
        boya.rect_stroke(ctx.content_rect(), 6, cizgi, egui::StrokeKind::Inside);
    }
}

/// `adaylar` önden arkaya sıralı öteki pencerelerdir; bütün alanlar pikseldir.
fn hedef_sec(
    piksel: Pos2,
    kendi: Rect,
    seritten_uzak: bool,
    koparilabilir: bool,
    olcek: f32,
    adaylar: &[(ViewportId, Rect)],
) -> BirakmaHedefi {
    let icinde = kendi.contains(piksel);
    // Sürükleme bu pencerede başladı: üst üste binen yerde önde olan budur.
    if !icinde && let Some((k, alan)) = adaylar.iter().find(|(_, a)| a.contains(piksel)) {
        return BirakmaHedefi::Pencere(*k, piksel.x - alan.min.x);
    }
    if koparilabilir && (!icinde || seritten_uzak) {
        // İmleç yeni pencerenin ilk sekmesinin üstünde kalsın.
        let k = piksel / olcek;
        return BirakmaHedefi::Yeni(pos2(k.x - 80.0, k.y - 24.0));
    }
    BirakmaHedefi::Yok
}

#[cfg(test)]
#[cfg(windows)]
mod sinama {
    use super::*;

    fn uygulama(ctx: &Context, sekme: usize) -> UcbirimUygulamasi {
        let cc = kilim_pencere::eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = UcbirimUygulamasi::yeni(&cc);
        app.tum_sekmeleri_kapat();
        app.profiller = kurulu_kabuklari_algila(&[], Some("cmd"));
        for _ in 0..sekme {
            app.yeni_sekme_ac(ctx, app.varsayilan_profil(), std::env::temp_dir());
        }
        app
    }

    fn kimlikler(sekmeler: &[Sekme]) -> Vec<u64> {
        sekmeler.iter().map(|s| s.id).collect()
    }

    #[test]
    fn sekme_pencereler_arasinda_oturumu_kapanmadan_gider_ve_doner() {
        let ctx = Context::default();
        let mut app = uygulama(&ctx, 3);
        let s = kimlikler(&app.sekmeler);
        app.sekmeyi_pencereye_al(&ctx, 1, None);
        assert_eq!(kimlikler(&app.sekmeler), [s[0], s[2]]);
        assert_eq!(app.etkin_sekme, 1, "etkin sekme aynı kalır");
        let ek = app.ek_pencereler[0].tanim.kimlik;
        assert_eq!(kimlikler(&app.ek_pencereler[0].ic.sekmeler), [s[1]]);

        app.sekmeyi_tasi(&ctx, 0, ek, 0);
        assert_eq!(kimlikler(&app.ek_pencereler[0].ic.sekmeler), [s[0], s[1]]);

        // Ek pencere çizilirken ana pencere hedef olur; boşalan ek pencere kalkar.
        app.pencereye_gec_ic(Some(ek));
        assert_eq!(kimlikler(&app.sekmeler), [s[0], s[1]]);
        assert!(!app.etkin_bolme().unwrap().cikti_mi());
        assert_eq!(app.tasima_hedefleri()[0].0, ViewportId::ROOT);
        app.sekmeyi_pencereye_al(&ctx, 0, Some(ViewportId::ROOT));
        app.sekmeyi_pencereye_al(&ctx, 0, Some(ViewportId::ROOT));
        app.pencereye_gec_ic(None);
        app.bos_pencereleri_kaldir();
        assert!(app.ek_pencereler.is_empty());
        assert_eq!(kimlikler(&app.sekmeler), [s[2], s[0], s[1]]);
        app.tum_sekmeleri_kapat();
    }

    #[test]
    fn tek_sekme_koparilmaz_ve_ek_pencere_kapaninca_yalniz_onun_sekmeleri_kapanir() {
        let ctx = Context::default();
        let mut app = uygulama(&ctx, 2);
        let s = kimlikler(&app.sekmeler);
        app.sekmeyi_pencereye_al(&ctx, 0, None);
        app.sekmeyi_pencereye_al(&ctx, 0, None);
        assert_eq!(app.ek_pencereler.len(), 1);

        app.pencereye_gec_ic(Some(app.ek_pencereler[0].tanim.kimlik));
        assert_eq!(app.kapatma_istegi(&ctx), KapatmaKarari::Kapat);
        app.pencereye_gec_ic(None);
        app.arka_plan_isleri(&ctx);
        assert!(app.ek_pencereler.is_empty());
        assert_eq!(kimlikler(&app.sekmeler), [s[1]]);

        // Ana pencere kapanırken ek pencerede sekme varsa uygulama sürer.
        app.yeni_sekme_ac(&ctx, app.varsayilan_profil(), std::env::temp_dir());
        app.sekmeyi_pencereye_al(&ctx, 1, None);
        assert_eq!(app.kapatma_istegi(&ctx), KapatmaKarari::TepsiyeGizle);
        assert!(app.sekmeler.is_empty() && app.baska_pencerede_sekme_var());
        app.tum_sekmeleri_kapat();
        assert!(!app.baska_pencerede_sekme_var());
    }

    /// Kabuk çıktısı ayrı iş parçacığından yeniden çizim isterken egui kilidi iç içe alınırsa
    /// arayüz donar.
    #[test]
    fn surukleme_kabuk_ciktisi_gelirken_kilitlenmez() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let (bitti, bekle) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let ctx = Context::default();
            let mut girdi = egui::RawInput::default();
            let bilgi = girdi.viewports.entry(ViewportId::ROOT).or_default();
            bilgi.inner_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)));
            bilgi.native_pixels_per_point = Some(1.0);
            let mut app = uygulama(&ctx, 0);
            let dur = std::sync::Arc::new(AtomicBool::new(false));
            let yazan: Vec<_> = (0..3)
                .map(|_| {
                    let (ctx, dur) = (ctx.clone(), dur.clone());
                    std::thread::spawn(move || {
                        while !dur.load(Ordering::Relaxed) {
                            ctx.request_repaint();
                        }
                    })
                })
                .collect();
            let cikti = ctx.run_ui(girdi, |ui| {
                for _ in 0..20_000 {
                    app.birakma_hedefi(ui.ctx(), pos2(100.0, 20.0), 36.0);
                    app.odagi_izle(ui.ctx());
                    app.uyandirmayi_yonelt(ui.ctx());
                }
            });
            cikti.textures_delta.clone().clear();
            dur.store(true, Ordering::Relaxed);
            for y in yazan {
                y.join().unwrap();
            }
            bitti.send(()).unwrap();
        });
        bekle
            .recv_timeout(Duration::from_secs(20))
            .expect("egui kilidi iç içe alındı");
    }

    #[test]
    fn birakma_yeri_pencereye_ya_da_disariya_gore_secilir() {
        let r = |x, y| Rect::from_min_size(pos2(x, y), vec2(800.0, 600.0));
        let (a, b) = (ViewportId::from_hash_of(1), ViewportId::from_hash_of(2));
        let adaylar = [(a, r(700.0, 0.0)), (b, r(1200.0, 0.0))];
        let sec = |p: Pos2, uzak, cok| hedef_sec(p, r(0.0, 0.0), uzak, cok, 2.0, &adaylar);
        assert_eq!(sec(pos2(750.0, 20.0), false, true), BirakmaHedefi::Yok);
        assert_eq!(
            sec(pos2(1250.0, 20.0), false, false),
            BirakmaHedefi::Pencere(a, 550.0)
        );
        assert_eq!(
            sec(pos2(1900.0, 20.0), false, false),
            BirakmaHedefi::Pencere(b, 700.0)
        );
        let yeni = BirakmaHedefi::Yeni(pos2(-30.0, 326.0));
        assert_eq!(sec(pos2(100.0, 700.0), true, true), yeni);
        assert_eq!(sec(pos2(100.0, 700.0), true, false), BirakmaHedefi::Yok);
        assert!(matches!(
            sec(pos2(100.0, 300.0), true, true),
            BirakmaHedefi::Yeni(_)
        ));
    }
}
