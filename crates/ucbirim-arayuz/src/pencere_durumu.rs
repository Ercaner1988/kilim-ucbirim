//! Pencerenin sekme dışı durumu: gizli sekmeler, tepsi, bildirim, yazma satırının gönderimi.

use super::*;
use crate::dikte::{DikteHatasi, Gorunum, Secim};

/// Köşeli yapıştırmadan sonra Enter bu kadar bekletilir: CLI'lar yapıştırmayı ayrı bir okumada
/// işler, hemen ardından gelen Enter'ı yapıştırmanın parçası sayıp göndermeyebilir. Kabukta da
/// iş takibi, komutu ekranda görebilsin diye beklenir.
const ENTER_GECIKMESI: Duration = Duration::from_millis(150);
const BILDIRIM_SURESI: Duration = Duration::from_millis(1600);

impl UcbirimUygulamasi {
    /// Sekmeyi oturumunu kapatmadan şeritten kaldırır. Son görünür sekme gizlenmez.
    pub(crate) fn sekmeyi_gizle(&mut self, idx: usize) {
        if self.sekmeler.len() < 2 || idx >= self.sekmeler.len() {
            return;
        }
        self.gizli_sekmeler.push(self.sekmeler.remove(idx));
        if self.etkin_sekme > idx || self.etkin_sekme >= self.sekmeler.len() {
            self.etkin_sekme -= 1;
        }
    }

    pub(crate) fn gizliyi_goster(&mut self, idx: usize) {
        if idx < self.gizli_sekmeler.len() {
            self.sekmeler.push(self.gizli_sekmeler.remove(idx));
            self.etkin_sekme = self.sekmeler.len() - 1;
        }
    }

    pub(crate) fn gizlileri_goster(&mut self) {
        while !self.gizli_sekmeler.is_empty() {
            self.gizliyi_goster(0);
        }
    }

    pub(crate) fn tepsi_var(&self) -> bool {
        self.tepsi.is_some()
    }

    pub(crate) fn pencereyi_gizle(&mut self, ctx: &Context) {
        self.gizlenen.insert(ctx.viewport_id());
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    /// Pencereleri tepsiden ya da simge durumundan öne getirir; gösterecek sekme yoksa açar.
    pub(crate) fn pencereyi_goster(&mut self, ctx: &Context) {
        if self.sekmeler.is_empty() && !self.baska_pencerede_sekme_var() {
            self.acilis_sekmeleri(ctx, None);
        }
        for k in self.tasima_hedefleri().into_iter().map(|(k, _)| k) {
            self.pencereyi_one_al(ctx, k);
        }
        if !self.sekmeler.is_empty() {
            self.pencereyi_one_al(ctx, ViewportId::ROOT);
        }
    }

    /// Çizilen pencerede sekme kalmadığında. Ek pencere yok olur; ana pencere, ek pencere varsa
    /// gizlenip onu bekler. Son pencereyse: gizli konsol çalışıyorsa tepside bekle (tepsi yoksa konsolu
    /// göster), hiçbiri yoksa kapan.
    pub(crate) fn sekme_kalmadiysa(&mut self, ctx: &Context) {
        if !self.sekmeler.is_empty() {
            return;
        }
        if self.ek_pencere_ciziliyor() {
            ctx.request_repaint_of(ViewportId::ROOT);
            return;
        }
        // İlk karelerde eframe pencereyi kendisi gösterir; gizleme yinelenmeli.
        let gorunuyor = !self.gizlenen.contains(&ViewportId::ROOT) || ctx.cumulative_frame_nr() < 5;
        if self.baska_pencerede_sekme_var() {
            if gorunuyor {
                self.pencereyi_gizle(ctx);
            }
        } else if self.gizli_sekmeler.is_empty() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            ctx.request_repaint();
        } else if !self.tepsi_var() {
            self.gizlileri_goster();
        } else if gorunuyor {
            self.pencereyi_gizle(ctx);
        }
    }

    /// Ayardaki tepsi tercihini uygular ve tepsiden gelen eylemleri çalıştırır.
    pub(crate) fn tepsiyi_esitle(&mut self, ctx: &Context) {
        if !self.ayar.tepsi_simgesi {
            self.tepsi = None;
            self.tepsi_dili = None;
            self.tepsi_denendi = false;
            return;
        }
        if self.tepsi.is_none() && !self.tepsi_denendi {
            self.tepsi_denendi = true;
            // Tesbih boncuğunu öteki Kilim uygulamalarının hiçbiri kullanmıyor.
            let png = include_bytes!("../assets/tepsi-tesbih.png");
            self.tepsi = Tepsi::kur(ctx, png, "Kilim Uçbirim")
                .inspect_err(|e| eprintln!("{e}"))
                .ok();
        }
        let Some(tepsi) = &self.tepsi else { return };
        let dil = self.ayar.arayuz_dili;
        if self.tepsi_dili != Some(dil) {
            self.tepsi_dili = Some(dil);
            tepsi.ogeleri_yaz(&[
                dil.metin("Pencereyi Göster", "Show Window"),
                dil.metin("Yeni Sekme", "New Tab"),
                dil.metin("Gizli Sekmeleri Göster", "Show Hidden Tabs"),
                "",
                dil.metin("Çık", "Quit"),
            ]);
        }
        let gizli = self.gizli_sekmeler.len();
        tepsi.ipucu_yaz(&if gizli == 0 {
            "Kilim Uçbirim".to_owned()
        } else {
            let ad = dil.metin("gizli sekme", "hidden tabs");
            format!("Kilim Uçbirim · {gizli} {ad}")
        });
        for olay in tepsi.al() {
            self.tepsi_olayi(ctx, olay);
        }
    }

    pub(crate) fn tepsi_olayi(&mut self, ctx: &Context, olay: TepsiOlayi) {
        match olay {
            TepsiOlayi::Tik | TepsiOlayi::Oge(0) => self.pencereyi_goster(ctx),
            TepsiOlayi::Balon => self.balon_sekmesine_git(ctx),
            TepsiOlayi::Oge(1) => {
                let (profil, dizin) = (self.varsayilan_profil(), self.etkin_dizin());
                self.yeni_sekme_ac(ctx, profil, dizin);
                self.pencereyi_goster(ctx);
            }
            TepsiOlayi::Oge(2) => {
                self.gizlileri_goster();
                self.pencereyi_goster(ctx);
            }
            TepsiOlayi::Oge(4) => {
                self.cikis_istendi = true;
                self.sekmeleri_son_kaydet();
                self.tum_sekmeleri_kapat();
                ctx.send_viewport_cmd(ViewportCommand::Close);
                ctx.request_repaint();
            }
            TepsiOlayi::Oge(_) => {}
        }
    }

    pub(crate) fn tum_sekmeleri_kapat(&mut self) {
        self.pencereye_gec_ic(None);
        self.gizlileri_goster();
        self.pencerenin_sekmelerini_kapat();
        self.ek_pencerelerde(Self::pencerenin_sekmelerini_kapat);
        self.bos_pencereleri_kaldir();
    }

    pub(crate) fn pencerenin_sekmelerini_kapat(&mut self) {
        for i in (0..self.sekmeler.len()).rev() {
            self.sekme_kapat(i);
        }
    }

    pub(crate) fn bildir(&mut self, metin: impl Into<String>) {
        self.bildirim = Some((metin.into(), Instant::now()));
    }

    /// Kısa süreli bildirim ("Metin kopyalandı"); tıklamayı ve odağı almaz.
    pub(crate) fn bildirimi_ciz(&mut self, ctx: &Context, palet: &TasarimPaleti) {
        let Some((metin, an)) = &self.bildirim else {
            return;
        };
        let Some(kalan) = BILDIRIM_SURESI.checked_sub(an.elapsed()) else {
            self.bildirim = None;
            return;
        };
        ctx.request_repaint_after(kalan);
        egui::Area::new(egui::Id::unique("ucbirim-bildirim"))
            .order(egui::Order::Tooltip)
            .anchor(
                egui::Align2::CENTER_BOTTOM,
                vec2(0.0, -56.0 - self.yazma.yukseklik),
            )
            .interactable(false)
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(palet.yuzey)
                    .stroke(egui::Stroke::new(1.0, palet.vurgu))
                    .corner_radius(6)
                    .inner_margin(egui::Margin::symmetric(12, 6))
                    .show(ui, |ui| {
                        let yazi = RichText::new(metin).size(12.5).color(palet.murekkep);
                        ui.add(egui::Label::new(yazi).extend());
                    });
            });
    }

    pub(crate) fn secimi_kopyala(&mut self, ctx: &Context) {
        if let Some(metin) = self.etkin_bolme().and_then(BolmeOturumu::secili_metin)
            && !metin.trim().is_empty()
        {
            ctx.copy_text(metin);
            self.bildir(
                self.ayar
                    .arayuz_dili
                    .metin("Metin kopyalandı", "Text copied"),
            );
        }
    }

    /// Panodaki görseli dosyaya yazar ve etkin kabuğa göre alıntılanmış yolunu döndürür.
    pub(crate) fn gorseli_yola_cevir(&mut self, gorsel: &egui::ColorImage) -> Option<String> {
        let tur = self.etkin_bolme()?.kabuk_turu();
        let dil = self.ayar.arayuz_dili;
        match pano_gorseli::kaydet(gorsel, &pano_gorseli::gorsel_dizini()) {
            Ok(yol) => {
                self.bildir(dil.metin("Görselin yolu yapıştırıldı", "Image path pasted"));
                Some(yolu_alintila(&yol, tur))
            }
            Err(e) => {
                let mesaj = dil.metin("Görsel kaydedilemedi", "Could not save the image");
                self.bildir(format!("{mesaj}: {e}"));
                None
            }
        }
    }

    /// Yolları etkin kabuğa göre alıntılayıp boşlukla birleştirir.
    fn yollari_birlestir(&self, yollar: &[PathBuf]) -> Option<String> {
        let tur = self.etkin_bolme()?.kabuk_turu();
        let metin: Vec<_> = yollar.iter().map(|y| yolu_alintila(y, tur)).collect();
        (!metin.is_empty()).then(|| metin.join(" "))
    }

    /// Gezgin'de kopyalanan dosyalar panoda metin ya da görsel değil, dosya listesidir; egui'nin
    /// yapıştırması onları görmez. Liste varsa alıntılanmış yollar döner.
    pub(crate) fn panodaki_dosyalar(&self) -> Option<String> {
        let mut pano = arboard::Clipboard::new().ok()?;
        self.yollari_birlestir(&pano.get().file_list().ok()?)
    }

    /// Yazma kutusuna yapıştırma: dosya yolları hemen gelir; ana pencerede metin ve görsel sonraki
    /// karede gelir.
    pub(crate) fn kutuya_yapistir(&mut self, ctx: &Context) -> Option<Event> {
        if let Some(yollar) = self.panodaki_dosyalar() {
            return Some(Event::Paste(yollar));
        }
        match panoyu_iste(ctx)? {
            Event::PasteImage(g) => self.gorseli_yola_cevir(&g).map(Event::Paste),
            olay => Some(olay),
        }
    }

    /// Etkin bölmeye yapıştırma.
    pub(crate) fn yapistir(&mut self, ctx: &Context) {
        if let Some(yollar) = self.panodaki_dosyalar() {
            self.pty_yapistir(&yollar);
            return;
        }
        match panoyu_iste(ctx) {
            Some(Event::Paste(metin)) => self.yapistir_istegi(metin),
            Some(Event::PasteImage(g)) => {
                if let Some(yol) = self.gorseli_yola_cevir(&g) {
                    self.pty_yapistir(&yol);
                }
            }
            _ => {}
        }
    }

    /// Pencereye bırakılan dosyalar: odak yazma satırındaysa ya da üstüne bırakıldıysa kutuya,
    /// değilse etkin bölmeye.
    pub(crate) fn birakilan_dosyalari_isle(&mut self, ctx: &Context) {
        let birakilan = birakilanlari_al(ctx);
        if self.modal_acik_mi() {
            return;
        }
        let Some(yollar) = self.yollari_birlestir(&birakilan.yollar) else {
            return;
        };
        let ustunde = birakilan
            .nokta
            .is_some_and(|n| self.yazma.alan.is_some_and(|a| a.contains(n)));
        if self.ayar.yazma_satiri && (self.yazma.odakta || ustunde) {
            self.yazma.sona_ekle(&yollar);
        } else if let Some(b) = self.etkin_bolme() {
            b.yazi_gonder(format!("{yollar} ").into_bytes());
            self.imlec.sifirla();
        }
    }

    /// Yazma satırındaki metni CLI satırına işler; `enter` ise ardından gönderir.
    pub(crate) fn yazma_gonder(&mut self, ctx: &Context, enter: bool) {
        let metin = self.yazma.taslak.trim_end_matches(['\r', '\n']).to_owned();
        let Some(bolme) = self.etkin_bolme() else {
            return;
        };
        if metin.trim().is_empty() || self.bekleyen_enter.is_some() {
            return;
        }
        let id = bolme.id;
        let koseli = bolme.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        // Köşeli yapıştırma yoksa kabuk her satır sonunu Enter sayar ve satırları çalıştırır.
        let calisir = !enter && !koseli && metin.contains(['\r', '\n']);
        if calisir && powershell_isteminde_mi(&*bolme.term.lock()) {
            bolme.yazi_gonder(powershell_ekleme_metni(&metin).into_bytes());
            self.imlec.sifirla();
        } else if calisir {
            self.bildir(self.ayar.arayuz_dili.metin(
                "Bu kabuk çok satırlı metni göndermeden alamıyor",
                "This shell cannot take several lines without running them",
            ));
            return;
        } else {
            self.pty_yapistir(&metin);
        }
        self.yazma.taslak.clear();
        self.yazma.oneri = None;
        if !enter {
            return;
        }
        self.bekleyen_enter = Some((id, Instant::now() + ENTER_GECIKMESI));
        self.bekleyen_enteri_gonder(ctx);
    }

    pub(crate) fn bekleyen_enteri_gonder(&mut self, ctx: &Context) {
        let Some((id, an)) = self.bekleyen_enter else {
            return;
        };
        let kalan = an.saturating_duration_since(Instant::now());
        if !kalan.is_zero() {
            ctx.request_repaint_after(kalan);
            return;
        }
        self.bekleyen_enter = None;
        // Metin hangi bölmeye gittiyse Enter da oraya: arada sekme değişmiş olabilir.
        if let Some(b) = self
            .pencereli_sekmeler()
            .find_map(|(_, s)| s.kok.as_ref()?.bul(id))
        {
            b.komut_izle();
            b.yazi_gonder(&b"\r"[..]);
        }
    }

    pub(crate) fn yazma_eylemini_uygula(&mut self, ctx: &Context, eylem: YazmaEylemi) {
        match eylem {
            YazmaEylemi::Gonder => self.yazma_gonder(ctx, true),
            YazmaEylemi::Ekle => self.yazma_gonder(ctx, false),
            YazmaEylemi::Dikte => self.dikteyi_degistir(ctx),
            YazmaEylemi::DikteAyari(kip, model) => {
                self.ayar.dikte_kipi = kip;
                self.ayar.dikte_modeli = model;
                if let Err(e) = Ayarlar::dikteyi_kaydet(kip, model) {
                    self.ayar_kaydedilemedi(&e);
                }
                self.yazma.odaklan();
            }
            YazmaEylemi::PanoIste => {
                let olay = self.kutuya_yapistir(ctx);
                self.yazma.ertelenen.extend(olay);
                ctx.request_repaint();
            }
        }
    }

    /// Sesle yazmayı başlatır ya da bitirir; metin hazır olunca yazma satırına düşer.
    pub(crate) fn dikteyi_degistir(&mut self, ctx: &Context) {
        let dil = self.ayar.arayuz_dili;
        if let Err(e) = self.yazma.dikte.degistir(Secim::from(&self.ayar)) {
            self.bildir(e.metin(dil));
        }
        self.yazma.odaklan();
        ctx.request_repaint();
    }

    /// Yazıya çevrilen sözü satırın sonuna ekler; göndermek kullanıcıya kalır.
    pub(crate) fn dikte_sonucunu_al(&mut self, ctx: &Context) {
        let dil = self.ayar.arayuz_dili;
        match self.yazma.dikte.sonuc(Secim::from(&self.ayar)) {
            Some(Ok(metin)) if matches!(self.yazma.dikte.gorunum(), Gorunum::Dinliyor(_)) => {
                self.yazma.akani_ekle(ctx, &metin);
            }
            Some(Ok(metin)) if !metin.is_empty() => self.yazma.sona_ekle(&metin),
            Some(Ok(_)) => self.bildir(DikteHatasi::SesYok.metin(dil)),
            Some(Err(e)) => {
                if let DikteHatasi::Yarim { metin, .. } = &e
                    && !metin.is_empty()
                {
                    self.yazma.sona_ekle(metin);
                }
                self.bildir(e.metin(dil));
            }
            None => {}
        }
        if self.yazma.dikte.gorunum() != Gorunum::Bos {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }

    pub(crate) fn yazma_satirini_ac(&mut self, ctx: &Context, acik: bool) {
        self.ayar.yazma_satiri = acik;
        if acik {
            self.yazma.odaklan();
        } else {
            self.yazma.odagi_birak(ctx);
        }
        if let Err(e) = Ayarlar::yazma_satirini_kaydet(acik) {
            self.ayar_kaydedilemedi(&e);
        }
    }

    fn ayar_kaydedilemedi(&mut self, e: &dyn std::fmt::Display) {
        let mesaj = self
            .ayar
            .arayuz_dili
            .metin("Ayar kaydedilemedi", "Settings not saved");
        self.bildir(format!("{mesaj}: {e}"));
    }

    /// Pencere görünmese de süren işler: uygulama konsolları, biten oturumlar, köprü. Ana pencere
    /// çizilirken bütün pencereler için birden yapılır.
    pub(crate) fn arka_plan_isleri(&mut self, ctx: &Context) {
        if self.ek_pencere_ciziliyor() {
            return;
        }
        self.odagi_izle(ctx);
        self.devralmalari_ac(ctx);
        self.istenen_sekmeleri_ac(ctx);
        self.ek_pencerelerde(|app| app.pencere_isleri(ctx));
        self.bos_pencereleri_kaldir();
        self.pencere_isleri(ctx);
        self.biten_isleri_bildir(ctx);
        self.kopru_durumunu_esitle();
        self.sekmeleri_ara_kaydet();
        self.uyandirmayi_yonelt(ctx);
    }

    fn pencere_isleri(&mut self, ctx: &Context) {
        self.cikan_sekmeleri_temizle(ctx);
        self.bekleyen_enteri_gonder(ctx);
        self.uyuyan_claudelari_surdur(ctx);
    }
}

/// Panodaki metni ya da görseli ister. Ana pencerede yanıt sonraki karede `Event::Paste` ya da
/// `Event::PasteImage` olarak gelir. eframe bu isteği ek pencerelerde yerine getirmez; orada pano
/// hemen okunur.
fn panoyu_iste(ctx: &Context) -> Option<Event> {
    if ctx.viewport_id() == ViewportId::ROOT {
        ctx.send_viewport_cmd(ViewportCommand::RequestPaste);
        return None;
    }
    let mut pano = arboard::Clipboard::new().ok()?;
    if let Ok(metin) = pano.get_text()
        && !metin.is_empty()
    {
        return Some(Event::Paste(metin.replace("\r\n", "\n")));
    }
    let g = pano.get_image().ok()?;
    let gorsel = egui::ColorImage::from_rgba_unmultiplied([g.width, g.height], &g.bytes);
    Some(Event::PasteImage(std::sync::Arc::new(gorsel)))
}

#[cfg(test)]
#[cfg(windows)]
mod sinama {
    use super::*;
    use crate::klavye_sinamasi::bas;
    use egui::{Modifiers, RawInput};

    fn cmd_uygulamasi(ctx: &Context) -> UcbirimUygulamasi {
        kabuk_uygulamasi(ctx, "cmd")
    }

    fn kabuk_uygulamasi(ctx: &Context, id: &str) -> UcbirimUygulamasi {
        let cc = kilim_pencere::eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = UcbirimUygulamasi::yeni(&cc);
        app.ayar.kisayollar = Default::default();
        app.tum_sekmeleri_kapat();
        let kabuk = kurulu_kabuklari_algila(&[], Some(id))
            .into_iter()
            .find(|p| p.id == id)
            .expect("kabuk Windows üzerinde bulunmalı");
        app.yeni_sekme_ac(ctx, kabuk, std::env::temp_dir());
        app
    }

    fn ekran(app: &UcbirimUygulamasi) -> String {
        let bolme = app.etkin_bolme().unwrap();
        bolme.tumunu_sec();
        let metin = bolme.secili_metin().unwrap_or_default();
        bolme.secimi_temizle();
        metin
    }

    fn bekle(app: &mut UcbirimUygulamasi, ctx: &Context, kosul: impl Fn(&str) -> bool) -> String {
        let bas = Instant::now();
        loop {
            app.bekleyen_enteri_gonder(ctx);
            let metin = ekran(app);
            if kosul(&metin) || bas.elapsed() > Duration::from_secs(10) {
                return metin;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    fn kare(app: &mut UcbirimUygulamasi, ctx: &Context, events: Vec<Event>) {
        let girdi = RawInput {
            events,
            ..Default::default()
        };
        ctx.run_ui(girdi, |ui| app.klavye_ve_pano_isle(ui.ctx()))
            .textures_delta
            .clear();
    }

    #[test]
    fn yazma_satiri_clideki_yazinin_arkasina_eklenip_gonderilir() {
        let ctx = Context::default();
        let mut app = cmd_uygulamasi(&ctx);
        app.ayar.yazma_satiri = true;
        bekle(&mut app, &ctx, |m| m.contains('>'));

        app.etkin_bolme().unwrap().yazi_gonder(&b"echo ON"[..]);
        app.yazma.odakta = true;
        // Odak yazma satırındayken harfler ve Esc uçbirime gitmez.
        kare(
            &mut app,
            &ctx,
            vec![
                Event::Text("KACAK".into()),
                bas(Key::Escape, Modifiers::NONE),
            ],
        );
        app.yazma.taslak = "EK\n".into();
        kare(&mut app, &ctx, vec![bas(Key::Enter, Modifiers::CTRL)]);
        let metin = bekle(&mut app, &ctx, |m| m.lines().any(|s| s.trim() == "ONEK"));
        assert!(metin.lines().any(|s| s.trim() == "ONEK"), "{metin}");
        assert!(!metin.contains("KACAK"), "{metin}");
        assert!(app.yazma.taslak.is_empty() && app.bekleyen_enter.is_none());
    }

    #[test]
    fn ctrl_shift_enter_gondermeden_ekler() {
        let ctx = Context::default();
        let mut app = cmd_uygulamasi(&ctx);
        app.ayar.yazma_satiri = true;
        bekle(&mut app, &ctx, |m| m.contains('>'));
        app.yazma.odakta = true;
        app.yazma.taslak = "echo BEKLE".into();
        kare(
            &mut app,
            &ctx,
            vec![bas(Key::Enter, Modifiers::CTRL | Modifiers::SHIFT)],
        );
        assert!(app.bekleyen_enter.is_none());
        let metin = bekle(&mut app, &ctx, |m| m.contains("echo BEKLE"));
        assert!(metin.contains("echo BEKLE"), "{metin}");
        assert!(!metin.lines().any(|s| s.trim() == "BEKLE"), "{metin}");
    }

    #[test]
    fn cok_satirli_ekleme_cmdde_calistirilmaz_taslak_kalir() {
        let ctx = Context::default();
        let mut app = cmd_uygulamasi(&ctx);
        app.ayar.yazma_satiri = true;
        bekle(&mut app, &ctx, |m| m.contains('>'));
        app.yazma.taslak = "echo BIR\necho IKI".into();
        app.yazma_gonder(&ctx, false);
        assert_eq!(app.yazma.taslak, "echo BIR\necho IKI");
        assert!(app.bildirim.is_some());

        // Tek satır eklenir; sondaki boşluk korunur, arkasına yazılan bitişmez.
        app.yazma.taslak = "echo A \n".into();
        app.yazma_gonder(&ctx, false);
        app.etkin_bolme().unwrap().yazi_gonder(&b"B"[..]);
        let metin = bekle(&mut app, &ctx, |m| m.contains("echo A B"));
        assert!(metin.contains("echo A B"), "{metin}");
        assert!(!metin.contains("BIR"), "{metin}");
    }

    #[test]
    fn cok_satirli_ekleme_powershellde_calistirilmadan_eklenir() {
        let ctx = Context::default();
        let mut app = kabuk_uygulamasi(&ctx, "powershell");
        for _ in 0..3 {
            if bekle(&mut app, &ctx, |m| m.contains("PS ")).contains("PS ") {
                break;
            }
        }
        app.yazma.taslak = "echo ('A'+'1')\necho ('A'+'2')".into();
        app.yazma_gonder(&ctx, false);
        assert!(app.yazma.taslak.is_empty(), "{}", ekran(&app));
        let eklendi = bekle(&mut app, &ctx, |m| m.contains(">> echo ('A'+'2')"));
        assert!(eklendi.contains(">> echo ('A'+'2')"), "{eklendi}");
        assert!(!eklendi.contains("A1"), "{eklendi}");

        app.etkin_bolme().unwrap().yazi_gonder(&b"\r"[..]);
        let sonuc = bekle(&mut app, &ctx, |m| m.contains("A2"));
        assert!(sonuc.contains("A1") && sonuc.contains("A2"), "{sonuc}");
    }

    #[test]
    fn birakilan_dosya_odaga_gore_kutuya_ya_da_ucbirime_gider() {
        use kilim_pencere::birakma::dosyalari_birak;
        let ctx = Context::default();
        let mut app = cmd_uygulamasi(&ctx);
        app.ayar.yazma_satiri = true;
        bekle(&mut app, &ctx, |m| m.contains('>'));

        app.yazma.odakta = true;
        app.yazma.taslak = "bak".into();
        dosyalari_birak(
            &ctx,
            ViewportId::ROOT,
            vec![r"C:\a b\film.mp4".into(), r"C:\r.png".into()],
            (0, 0),
        );
        app.birakilan_dosyalari_isle(&ctx);
        assert_eq!(app.yazma.taslak, r#"bak "C:\a b\film.mp4" C:\r.png "#);

        app.yazma.odakta = false;
        dosyalari_birak(
            &ctx,
            ViewportId::ROOT,
            vec![r"C:\ucbirime.png".into()],
            (0, 0),
        );
        app.birakilan_dosyalari_isle(&ctx);
        let metin = bekle(&mut app, &ctx, |m| m.contains("ucbirime.png"));
        assert!(metin.contains("ucbirime.png"), "{metin}");
        assert!(!metin.contains("film.mp4"), "{metin}");
    }

    #[test]
    fn gondermeden_once_ayni_karedeki_yapistirma_kutuya_girer() {
        let ctx = Context::default();
        let mut app = cmd_uygulamasi(&ctx);
        app.ayar.yazma_satiri = true;
        bekle(&mut app, &ctx, |m| m.contains('>'));
        let cizerek = |app: &mut UcbirimUygulamasi, events: Vec<Event>| {
            let girdi = RawInput {
                events,
                ..Default::default()
            };
            ctx.run_ui(girdi, |ui| {
                app.klavye_ve_pano_isle(ui.ctx());
                let palet = TasarimPaleti::baglamdan(ui.ctx());
                app.yazma.ciz(ui, &palet, &Ayarlar::default());
            })
            .textures_delta
            .clear();
        };
        app.yazma.odaklan();
        cizerek(&mut app, vec![]);
        cizerek(&mut app, vec![]);
        assert!(app.yazma.odakta);

        app.yazma.taslak = "echo ".into();
        cizerek(
            &mut app,
            vec![
                Event::Paste("YENI".into()),
                bas(Key::Enter, Modifiers::CTRL),
            ],
        );
        assert!(app.yazma.taslak.contains("YENI"), "{}", app.yazma.taslak);
        cizerek(&mut app, vec![]);
        assert!(app.yazma.taslak.is_empty(), "{}", app.yazma.taslak);
        let metin = bekle(&mut app, &ctx, |m| m.contains("YENI"));
        assert!(metin.contains("YENI"), "{metin}");
    }

    #[test]
    fn gizli_sekme_oturumu_kapanmaz_ve_geri_gelir() {
        let ctx = Context::default();
        let mut app = cmd_uygulamasi(&ctx);
        let ilk = app.sekmeler[0].id;
        app.sekmeyi_gizle(0);
        assert_eq!(app.sekmeler.len(), 1, "son görünür sekme gizlenmez");

        app.eylemi_calistir(&ctx, Eylem::YeniSekme);
        let ikinci = app.sekmeler[1].id;
        app.sekme_eylemini_uygula(&ctx, SekmeEylemi::Gizle(0));
        assert_eq!(app.sekmeler[app.etkin_sekme].id, ikinci);
        assert_eq!(app.gizli_sekmeler[0].id, ilk);
        // Görünür sekmeleri kapatan eylemler gizliye dokunmaz; tepsi yokken gizli geri gelir.
        app.sekme_eylemini_uygula(&ctx, SekmeEylemi::Kapat(0));
        assert_eq!(app.sekmeler.len(), 1);
        assert_eq!(app.sekmeler[app.etkin_sekme].id, ilk);
        assert!(!app.etkin_bolme().unwrap().cikti_mi());
    }

    #[test]
    fn arkada_ve_gizli_acilan_sekme_etkin_sekmeyi_degistirmez() {
        let ctx = Context::default();
        let mut app = cmd_uygulamasi(&ctx);
        let ilk = app.sekmeler[0].id;
        for yer in [SekmeYeri::Arkada, SekmeYeri::Gizli] {
            let profil = app.sekmeler[0].baslangic_kabugu.clone();
            let oturum = app
                .yeni_oturum_kur(&ctx, profil.clone(), std::env::temp_dir())
                .unwrap();
            app.sekme_ekle(oturum, profil, yer);
            assert_eq!(app.sekmeler[app.etkin_sekme].id, ilk);
        }
        assert_eq!((app.sekmeler.len(), app.gizli_sekmeler.len()), (2, 1));
    }
}
