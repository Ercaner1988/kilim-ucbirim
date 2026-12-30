//! Ortak pencere çerçevesi, `KilimUygulama` sözleşmesi ve tepkisel (0 boşta yük) kare akışı.

use crate::ayar::{KapatmaKarari, PencereDugmeStili, PencereYapilandirma};
use crate::dugmeler::{DUGME_GENISLIK, DugmeBolgeleri, PencereTusu, pencere_denetimlerini_ciz};
use crate::tasarim::TasarimPaleti;
use crate::win32::{BaslikHitBilgisi, Win32Cerceve};
use egui::{
    Align, CentralPanel, Context, Frame, Layout, Margin, Panel, Pos2, Rect, Ui, Vec2,
    ViewportCommand, ViewportId, vec2,
};
use kilim_tema::{Rol, RolVer, TemaTercihi};
use std::collections::HashMap;

/// Uygulamanın ana pencere dışında, aynı süreçte açık tuttuğu pencere.
#[derive(Clone, Debug)]
pub struct EkPencere {
    pub kimlik: ViewportId,
    /// Süreç içinde benzersiz olmalı: Windows penceresi bununla bulunur.
    pub baslik: String,
    /// İlk açılış yeri (mantıksal px); yoksa Windows seçer.
    pub konum: Option<Pos2>,
    /// İlk açılış boyutu.
    pub boyut: Vec2,
}

/// Uygulamanın pencere düzeyindeki işlemleri yönetmesi için verilen güvenli denetim tutamacı.
pub struct PencereDenetimi {
    ctx: Context,
    etkilesimli_alanlar: Vec<Rect>,
    gizle_istendi: bool,
    kapat_istendi: bool,
}

impl PencereDenetimi {
    fn yeni(ctx: Context) -> Self {
        Self {
            ctx,
            etkilesimli_alanlar: Vec::new(),
            gizle_istendi: false,
            kapat_istendi: false,
        }
    }

    /// Başlık çubuğu içindeki tıklanabilir bir öğenin dikdörtgenini bildirir (ör. sekme, `+`, `⌄`),
    /// böylece Win32 `WM_NCHITTEST` burayı `HTCAPTION` yerine `HTCLIENT` sayar.
    pub fn etkilesimli_ekle(&mut self, rect: Rect) {
        self.etkilesimli_alanlar.push(rect);
    }

    /// Pencereyi simge durumuna küçültür.
    pub fn kucult(&self) {
        self.ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
    }

    /// Pencereyi büyütür veya önceki boyutuna döndürür.
    pub fn buyut_degistir(&self) {
        let buyuk = self.ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        self.ctx
            .send_viewport_cmd(ViewportCommand::Maximized(!buyuk));
    }

    /// Pencereyi kapatma isteği gönderir (uygulamanın `kapatma_istegi` kararına tabi).
    pub fn kapat(&mut self) {
        self.kapat_istendi = true;
    }

    /// Pencereyi gizler (Nazar tepsi kipi).
    pub fn gizle(&mut self) {
        self.gizle_istendi = true;
    }

    /// Sürükleme hareketini manuel başlatır (Windows dışı / yedek yol).
    pub fn suruklemeyi_baslat(&self) {
        self.ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

/// Nazar, İbnünnedim ve Kilim Uçbirim'in ortak pencere çerçevesini tüketmek için uyguladığı sözleşme.
pub trait KilimUygulama {
    fn tercih(&self) -> &TemaTercihi;
    fn tercih_mut(&mut self) -> &mut TemaTercihi;

    /// Her karenin başında, çerçeve [`Self::tercih`]'i okumadan önce çağrılır (ortak temayı izlemek
    /// için: `tercih.ortaktan_tazele(ctx)`). Öntanımlı: bir şey yapmaz.
    fn kare_basi(&mut self, _ctx: &Context) {}

    /// Pencere görünmese de (tepside, simge durumunda) her uyanışta, çizimden önce çağrılır.
    /// Burada çizim yapılmaz; tepsi olayları ve arka plan işleri için. Öntanımlı: bir şey yapmaz.
    fn arka_plan(&mut self, _ctx: &Context) {}

    /// Üst başlık / sekme çubuğunun sol ve orta bölümünü çizer.
    /// Sağdaki pencere denetim düğmeleri (`—`, `☐`, `×`) katman tarafından yerleştirilir.
    fn ust_cubuk(&mut self, ui: &mut Ui, denetim: &mut PencereDenetimi);

    /// Pencerenin ana gövdesini çizer (`CentralPanel` içinde).
    fn govde(&mut self, ui: &mut Ui, denetim: &mut PencereDenetimi);

    /// Kapatma isteği (`×`, `Alt+F4`) geldiğinde uygulamanın ne yapacağını belirler.
    fn kapatma_istegi(&mut self, _ctx: &Context) -> KapatmaKarari {
        KapatmaKarari::Kapat
    }

    /// Ana pencereyle birlikte açık duracak pencereler. Listeden çıkan pencere yok olur.
    fn ek_pencereler(&self) -> Vec<EkPencere> {
        Vec::new()
    }

    /// Sonraki çağrılar bu pencere içindir (`None`: ana pencere). Pencere artık yoksa `false`.
    fn pencereye_gec(&mut self, _kimlik: Option<ViewportId>) -> bool {
        false
    }

    /// Ekran DPI ölçeği değiştiğinde çağrılır (`%100 ↔ %125`).
    fn olcek_degisti(&mut self, _yeni_ppp: f32) {}
}

/// Tek bir işletim sistemi penceresinin çerçeve durumu.
#[derive(Default)]
struct PencereDurumu {
    win32: Option<Win32Cerceve>,
    son_ppp: f32,
}

/// `eframe::App` sarmalayıcısı: Kilim çerçevesi + Win32 alt sınıfı + tepkisel çizim.
pub struct KilimCerceve<A: KilimUygulama> {
    pub uygulama: A,
    pub ayar: PencereYapilandirma,
    ana: PencereDurumu,
    ekler: HashMap<ViewportId, PencereDurumu>,
}

fn baslangic_hit(ayar: &PencereYapilandirma) -> BaslikHitBilgisi {
    BaslikHitBilgisi {
        baslik_yuksekligi: ayar.baslik_yuksekligi,
        dugmeler: DugmeBolgeleri::default(),
        etkilesimli_alanlar: Vec::new(),
        kenarlik_kalinligi: ayar.kenarlik_kalinligi,
        boyutlanabilir: true,
        yerel_baslik_tuslari: ayar.dugme_stili == PencereDugmeStili::WindowsKilim,
    }
}

impl<A: KilimUygulama> KilimCerceve<A> {
    pub fn yeni(cc: &eframe::CreationContext<'_>, uygulama: A, ayar: PencereYapilandirma) -> Self {
        kilim_tema::giydir(&cc.egui_ctx, uygulama.tercih());
        // Yazı tipleri burada KURULMAZ: `calistir` varsayılan Inter'i uygulama kurucusundan
        // önce kurar. Burada `set_fonts` uygulamanın kendi yazılarını (Nazar: Segoe +
        // Phosphor simgeleri, `kalin` ailesi) silip `×` gibi simgeleri kutuya çeviriyordu.

        let ana = PencereDurumu {
            win32: Win32Cerceve::kur(cc, baslangic_hit(&ayar)),
            son_ppp: cc.egui_ctx.pixels_per_point(),
        };
        Self {
            uygulama,
            ayar,
            ana,
            ekler: HashMap::new(),
        }
    }

    /// Bir kareyi çizer; hem canlı `eframe` hem başsız `egui_kittest` tarafından doğrudan çağrılabilir.
    pub fn kare(&mut self, ui: &mut Ui) {
        let mut ana = std::mem::take(&mut self.ana);
        self.pencere_karesi(ui, &mut ana, true);
        self.ana = ana;
        self.ek_pencereleri_ciz(ui.ctx());
    }

    fn ek_pencereleri_ciz(&mut self, ctx: &Context) {
        let pencereler = self.uygulama.ek_pencereler();
        self.ekler
            .retain(|k, _| pencereler.iter().any(|p| p.kimlik == *k));
        for p in pencereler {
            let mut kurucu = self.ayar.gorunum(&p.baslik).with_inner_size(p.boyut);
            if let Some(konum) = p.konum {
                kurucu = kurucu.with_position(konum);
            }
            ctx.show_viewport_immediate(p.kimlik, kurucu, |ui, _| {
                if !self.uygulama.pencereye_gec(Some(p.kimlik)) {
                    return;
                }
                let mut durum = self.ekler.remove(&p.kimlik).unwrap_or_default();
                if durum.win32.is_none() {
                    let hit = baslangic_hit(&self.ayar);
                    durum.win32 = Win32Cerceve::basliktan_kur(ui.ctx(), p.kimlik, &p.baslik, hit);
                }
                self.pencere_karesi(ui, &mut durum, false);
                self.ekler.insert(p.kimlik, durum);
                self.uygulama.pencereye_gec(None);
            });
        }
    }

    fn pencere_karesi(&mut self, ui: &mut Ui, durum: &mut PencereDurumu, ana: bool) {
        let ctx = ui.ctx().clone();

        let yeni_ppp = ctx.pixels_per_point();
        if (yeni_ppp - durum.son_ppp).abs() > 1e-4 {
            durum.son_ppp = yeni_ppp;
            self.uygulama.olcek_degisti(yeni_ppp);
        }

        if ctx.input(|i| i.viewport().close_requested()) {
            match self.uygulama.kapatma_istegi(&ctx) {
                KapatmaKarari::Kapat => {}
                KapatmaKarari::TepsiyeGizle => {
                    ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                    ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                }
                KapatmaKarari::IptalEt => {
                    ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                }
            }
        }

        self.uygulama.kare_basi(&ctx);
        let tercih = *self.uygulama.tercih();
        let buyutulmus = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let palet = TasarimPaleti::baglamdan(&ctx);
        let nc_durum = durum
            .win32
            .as_ref()
            .map_or_else(Default::default, Win32Cerceve::dugme_durumu);

        let mut denetim = PencereDenetimi::yeni(ctx.clone());
        let mut dugme_bolgeleri = DugmeBolgeleri::default();

        // Maksimize durumda kenarlık boşluğunu sıfıra veya çok ince şeride indirmek
        // yerine dış Kilim çerçevesini koruyoruz; iç alan `kenarlik_kalinligi` kadar daralır.
        let kalinlik = if buyutulmus {
            self.ayar.kenarlik_kalinligi.min(4.0)
        } else {
            self.ayar.kenarlik_kalinligi
        };

        kilim_tema::cerceve_kalinlikli(ui, &tercih, kalinlik, |ui| {
            let dugme_alani = match self.ayar.dugme_stili {
                PencereDugmeStili::WindowsKilim => DUGME_GENISLIK * 3.0,
                PencereDugmeStili::Boncuk => 96.0,
            };

            let ust_cerceve = Frame::NONE.inner_margin(Margin::ZERO);
            Panel::top("kilim-pencere-ust")
                .exact_size(self.ayar.baslik_yuksekligi)
                .rol(Rol::UstCubuk)
                .frame(ust_cerceve)
                .show_separator_line(false)
                .show(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let ic_genislik = (ui.available_width() - dugme_alani).max(80.0);
                        ui.allocate_ui_with_layout(
                            vec2(ic_genislik, self.ayar.baslik_yuksekligi),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                self.uygulama.ust_cubuk(ui, &mut denetim);
                            },
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            dugme_bolgeleri = pencere_denetimlerini_ciz(
                                ui,
                                &palet,
                                self.ayar.dugme_stili,
                                self.ayar.baslik_yuksekligi,
                                buyutulmus,
                                nc_durum,
                            );
                        });
                    });
                });

            CentralPanel::no_frame()
                .rol(Rol::Zemin)
                .frame(Frame::NONE)
                .show(ui, |ui| {
                    self.uygulama.govde(ui, &mut denetim);
                });
        });

        if dugme_bolgeleri.surukle {
            denetim.suruklemeyi_baslat();
        }
        if let Some(tus) = dugme_bolgeleri.tiklanan {
            match tus {
                PencereTusu::Kucult => denetim.kucult(),
                PencereTusu::Buyut => denetim.buyut_degistir(),
                PencereTusu::Kapat => denetim.kapat(),
            }
        }

        if denetim.gizle_istendi {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        } else if denetim.kapat_istendi {
            match self.uygulama.kapatma_istegi(&ctx) {
                // Ek pencere, uygulamanın listesinden çıkınca yok olur.
                KapatmaKarari::Kapat if !ana => {}
                KapatmaKarari::Kapat => ctx.send_viewport_cmd(ViewportCommand::Close),
                KapatmaKarari::TepsiyeGizle => {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                }
                KapatmaKarari::IptalEt => {}
            }
        }

        if let Some(w32) = &durum.win32 {
            w32.guncelle(BaslikHitBilgisi {
                baslik_yuksekligi: self.ayar.baslik_yuksekligi,
                dugmeler: dugme_bolgeleri,
                etkilesimli_alanlar: denetim.etkilesimli_alanlar,
                kenarlik_kalinligi: kalinlik,
                boyutlanabilir: true,
                yerel_baslik_tuslari: self.ayar.dugme_stili == PencereDugmeStili::WindowsKilim,
            });
        }
    }
}

impl<A: KilimUygulama> eframe::App for KilimCerceve<A> {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.uygulama.arka_plan(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.kare(ui);
    }
}
