//! `ucbirim-arayuz`: Sekmeli, bölünmüş ve Kilim temalı uçbirim uygulaması.

mod devralma;
pub mod kopru;
pub mod pencereler;
pub mod sekme_cubugu;

use egui::{Context, Event, Frame, Key, RichText, TextEdit, Ui, ViewportCommand, Window, vec2};
use kilim_pencere::{
    KapatmaKarari, KilimUygulama, PencereDenetimi, TasarimPaleti, bagdastirici_ozeti,
};
use kilim_tema::{Rol, RolVer, TemaTercihi, Varyant};
use kopru::{KopruDurumu, taniticilari_topla};
use pencereler::{
    PaletSecimi, YapistirmaKarari, ayarlar_penceresi_ciz, buyruk_paleti_ciz,
    hakkinda_penceresi_ciz, kapatma_boncugu, yapistirma_onayi_ciz, yeniden_adlandir_penceresi_ciz,
};
use sekme_cubugu::{Sekme, SekmeEylemi, sekme_cubugunu_ciz};
use std::path::PathBuf;
use ucbirim_ayar::{Ayarlar, Eylem};
use ucbirim_cekirdek::alacritty_terminal::term::TermMode;
use ucbirim_cekirdek::alacritty_terminal::term::search::Match;
use ucbirim_cekirdek::{
    BolmeOturumu, KabukProfili, YapistirmaAnalizi, kurulu_kabuklari_algila, pencere_boyutu,
    yapistirma_analiz_et, yolu_alintila,
};
use ucbirim_tuval::{
    BolmeDugumu, BolmeYonu, ImlecDurumu, TuvalEylemi, bolme_agacini_ciz, dugumu_bol, dugumu_kapat,
    olaylari_vt_yap, yazilari_kur,
};

pub const TEMA_ADI: &str = "kilim-ucbirim";

pub struct UcbirimUygulamasi {
    tercih: TemaTercihi,
    ayar: Ayarlar,
    profiller: Vec<KabukProfili>,
    sekmeler: Vec<Sekme>,
    etkin_sekme: usize,
    sonraki_id: u64,
    imlec: ImlecDurumu,
    suruklenen_sekme: Option<usize>,
    gpu_ozet: String,

    yapistirma_onayi: Option<YapistirmaAnalizi>,
    ayarlar_acik: bool,
    ayar_durum_mesaji: Option<String>,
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
    /// Yerel komut köprüsü; yalnız ayarlardan açıkken vardır.
    kopru: Option<KopruDurumu>,
    kopru_son_tazeleme: Option<std::time::Instant>,
    /// `-Embedding` ile açıldıysa ilk devralmanın beklendiği son an.
    devralma_bekleme: Option<std::time::Instant>,
}

impl UcbirimUygulamasi {
    pub fn yeni(cc: &kilim_pencere::eframe::CreationContext<'_>) -> Self {
        let varsayilan_tercih = TemaTercihi::varsayilan(Varyant::CamGobegiAltin);
        let tercih = TemaTercihi::yukle(TEMA_ADI, varsayilan_tercih);
        let mut ayar = Ayarlar::yukle();
        ayar.sinirlari_duzelt();

        yazilari_kur(&cc.egui_ctx, &ayar.yazi_tipi);

        let profiller =
            kurulu_kabuklari_algila(&ayar.ozel_kabuklar, ayar.varsayilan_kabuk.as_deref());
        let gpu_ozet = bagdastirici_ozeti(cc.wgpu_render_state.as_ref());

        let mut app = Self {
            tercih,
            ayar,
            profiller,
            sekmeler: Vec::new(),
            etkin_sekme: 0,
            sonraki_id: 1,
            imlec: ImlecDurumu::default(),
            suruklenen_sekme: None,
            gpu_ozet,
            yapistirma_onayi: None,
            ayarlar_acik: false,
            ayar_durum_mesaji: None,
            palet_acik: false,
            palet_sorgu: String::new(),
            hakkinda_acik: false,
            arama_acik: false,
            arama_sorgu: String::new(),
            arama_eslesmeleri: Vec::new(),
            arama_etkin_idx: 0,
            yeniden_adlandir_idx: None,
            yeniden_adlandir_tampon: String::new(),
            onceki_modal_acik: false,
            kopru: None,
            kopru_son_tazeleme: None,
            devralma_bekleme: None,
        };

        devralma::uyandirici_kur(&cc.egui_ctx);
        if devralma::gomulu_baslatildi() {
            // COM devri için açıldı: varsayılan kabuk yerine gelen konsolu bekle.
            app.devralma_bekleme = Some(std::time::Instant::now() + devralma::ILK_DEVRALMA_BEKLEME);
        } else {
            // `kilim-ucbirim --dizin <yol>` (Gezgin'de "Kilim'de aç") ayardaki dizinden önce gelir.
            let bas_dizin =
                komut_satiri_dizini().unwrap_or_else(|| app.ayar.etkin_baslangic_dizini());
            let varsayilan = app.varsayilan_profil();
            app.yeni_sekme_ac(&cc.egui_ctx, varsayilan, bas_dizin);
        }
        app
    }

    fn sonraki_kimlik(&mut self) -> u64 {
        let id = self.sonraki_id;
        self.sonraki_id += 1;
        id
    }

    fn varsayilan_profil(&self) -> KabukProfili {
        self.profiller
            .iter()
            .find(|p| p.varsayilan_mi)
            .or_else(|| self.profiller.first())
            .cloned()
            .unwrap_or(KabukProfili {
                id: "cmd".into(),
                ad: "Command Prompt".into(),
                program: "cmd.exe".into(),
                argumanlar: Vec::new(),
                baslangic_dizini: None,
                tur: ucbirim_cekirdek::KabukTuru::Cmd,
                varsayilan_mi: true,
            })
    }

    fn yeni_oturum_kur(
        &mut self,
        ctx: &Context,
        profil: KabukProfili,
        dizin: PathBuf,
    ) -> Option<BolmeOturumu> {
        let id = self.sonraki_kimlik();
        let hedef_dizin = profil
            .baslangic_dizini
            .clone()
            .filter(|p| p.is_dir())
            .unwrap_or(dizin);
        let boyut = pencere_boyutu(100, 30, 8.0, 17.0);
        BolmeOturumu::yeni(
            id,
            profil,
            hedef_dizin,
            boyut,
            self.ayar.kaydirma_gecmisi,
            ctx.clone(),
        )
        .inspect_err(|e| eprintln!("oturum başlatılamadı: {e}"))
        .ok()
    }

    pub fn yeni_sekme_ac(&mut self, ctx: &Context, profil: KabukProfili, dizin: PathBuf) {
        let Some(oturum) = self.yeni_oturum_kur(ctx, profil.clone(), dizin) else {
            return;
        };
        self.sekme_ekle(oturum, profil);
    }

    fn sekme_ekle(&mut self, oturum: BolmeOturumu, profil: KabukProfili) {
        let bolme_id = oturum.id;
        let sekme_id = self.sonraki_kimlik();
        self.sekmeler.push(Sekme {
            id: sekme_id,
            ozel_ad: None,
            kok: Some(BolmeDugumu::yaprak(oturum)),
            odakli_bolme: bolme_id,
            baslangic_kabugu: profil,
        });
        self.etkin_sekme = self.sekmeler.len().saturating_sub(1);
    }

    fn etkin_bolme(&self) -> Option<&BolmeOturumu> {
        let s = self.sekmeler.get(self.etkin_sekme)?;
        s.kok.as_ref()?.bul(s.odakli_bolme)
    }

    fn etkin_bolme_mut(&mut self) -> Option<&mut BolmeOturumu> {
        let s = self.sekmeler.get_mut(self.etkin_sekme)?;
        s.kok.as_mut()?.bul_mut(s.odakli_bolme)
    }

    fn etkin_dizin(&self) -> PathBuf {
        self.etkin_bolme().map_or_else(
            || self.ayar.etkin_baslangic_dizini(),
            |b| b.calisma_dizini(),
        )
    }

    fn sekme_kapat(&mut self, idx: usize) {
        if idx >= self.sekmeler.len() {
            return;
        }
        let mut s = self.sekmeler.remove(idx);
        if let Some(mut kok) = s.kok.take() {
            let mut idler = Vec::new();
            kok.tum_id_ler(&mut idler);
            for id in idler {
                if let Some(b) = kok.bul_mut(id) {
                    b.kapat();
                }
            }
        }
        if self.etkin_sekme >= self.sekmeler.len() && !self.sekmeler.is_empty() {
            self.etkin_sekme = self.sekmeler.len() - 1;
        }
    }

    fn bolme_bol(&mut self, ctx: &Context, yon: BolmeYonu) {
        let Some(sekme) = self.sekmeler.get(self.etkin_sekme) else {
            return;
        };
        let hedef_id = sekme.odakli_bolme;
        let (profil, dizin) = match sekme.kok.as_ref().and_then(|k| k.bul(hedef_id)) {
            Some(b) => (b.profil.clone(), b.calisma_dizini()),
            None => (
                sekme.baslangic_kabugu.clone(),
                self.ayar.etkin_baslangic_dizini(),
            ),
        };

        let Some(yeni_oturum) = self.yeni_oturum_kur(ctx, profil, dizin) else {
            return;
        };
        let yeni_id = yeni_oturum.id;

        if let Some(sekme) = self.sekmeler.get_mut(self.etkin_sekme)
            && let Some(kok) = sekme.kok.take()
        {
            let (yeni_kok, kullanilmayan) = dugumu_bol(kok, hedef_id, yon, yeni_oturum);
            if let Some(mut artan) = kullanilmayan {
                artan.kapat();
            } else {
                sekme.odakli_bolme = yeni_id;
            }
            sekme.kok = Some(yeni_kok);
        }
    }

    fn etkin_bolmeyi_kapat(&mut self, ctx: &Context) {
        let Some(sekme) = self.sekmeler.get_mut(self.etkin_sekme) else {
            return;
        };
        let hedef_id = sekme.odakli_bolme;
        if let Some(kok) = sekme.kok.take() {
            sekme.kok = dugumu_kapat(kok, hedef_id);
        }
        match &self.sekmeler[self.etkin_sekme].kok {
            Some(k) => {
                self.sekmeler[self.etkin_sekme].odakli_bolme = k.ilk_id();
            }
            None => {
                self.sekmeler.remove(self.etkin_sekme);
                if self.sekmeler.is_empty() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                } else if self.etkin_sekme >= self.sekmeler.len() {
                    self.etkin_sekme = self.sekmeler.len() - 1;
                }
            }
        }
    }

    fn cikan_sekmeleri_temizle(&mut self, ctx: &Context) {
        let mut kapanacak = Vec::new();
        for (i, s) in self.sekmeler.iter().enumerate() {
            if s.kok.as_ref().is_some_and(BolmeDugumu::cikti_mi_hepsi) {
                kapanacak.push(i);
            }
        }
        for i in kapanacak.into_iter().rev() {
            self.sekme_kapat(i);
        }
        if self.sekmeler.is_empty() && !self.devralma_bekleniyor() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn yapistir_istegi(&mut self, metin: String) {
        if metin.is_empty() {
            return;
        }
        let analiz = yapistirma_analiz_et(&metin, self.ayar.cok_satirli_yapistirma_onayi);
        if analiz.onay_gerekli {
            self.yapistirma_onayi = Some(analiz);
        } else {
            self.pty_yapistir(&metin);
        }
    }

    fn pty_yapistir(&mut self, metin: &str) {
        if let Some(b) = self.etkin_bolme_mut() {
            let bracketed = b.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
            if bracketed {
                b.yazi_gonder(&b"\x1b[200~"[..]);
                b.yazi_gonder(metin.as_bytes().to_vec());
                b.yazi_gonder(&b"\x1b[201~"[..]);
            } else {
                let cr = metin.replace("\r\n", "\r").replace('\n', "\r");
                b.yazi_gonder(cr.into_bytes());
            }
            self.imlec.sifirla();
        }
    }

    fn eylemi_calistir(&mut self, ctx: &Context, eylem: Eylem) {
        match eylem {
            Eylem::SonrakiSekme if !self.sekmeler.is_empty() => {
                self.etkin_sekme = (self.etkin_sekme + 1) % self.sekmeler.len();
            }
            Eylem::OncekiSekme if !self.sekmeler.is_empty() => {
                self.etkin_sekme =
                    (self.etkin_sekme + self.sekmeler.len() - 1) % self.sekmeler.len();
            }
            Eylem::SekmeyeGit(n) => {
                let idx = usize::from(n.saturating_sub(1));
                if idx < self.sekmeler.len() {
                    self.etkin_sekme = idx;
                }
            }
            Eylem::YeniSekme => {
                let profil = self.varsayilan_profil();
                let dizin = self.etkin_dizin();
                self.yeni_sekme_ac(ctx, profil, dizin);
            }
            Eylem::SekmeVeyaBolmeKapat => {
                self.etkin_bolmeyi_kapat(ctx);
            }
            Eylem::KabukAc(n) => {
                if let Some(p) = self
                    .profiller
                    .get(usize::from(n.saturating_sub(1)))
                    .cloned()
                {
                    let dizin = self.etkin_dizin();
                    self.yeni_sekme_ac(ctx, p, dizin);
                }
            }
            Eylem::Kopyala => {
                if let Some(metin) = self.etkin_bolme().and_then(BolmeOturumu::secili_metin)
                    && !metin.is_empty()
                {
                    ctx.copy_text(metin);
                }
            }
            Eylem::Yapistir => {
                // `ViewportCommand::RequestPaste` `egui` içinden `Event::Paste` üretir.
                ctx.send_viewport_cmd(ViewportCommand::RequestPaste);
            }
            Eylem::BuyrukPaleti => {
                self.palet_acik = !self.palet_acik;
                self.palet_sorgu.clear();
            }
            Eylem::Ayarlar => {
                self.ayarlar_acik = !self.ayarlar_acik;
                self.ayar_durum_mesaji = None;
            }
            Eylem::GecmisteAra => {
                self.arama_acik = !self.arama_acik;
                if !self.arama_acik {
                    self.arama_eslesmeleri.clear();
                }
            }
            Eylem::GecmisteGeriAra => {
                // Alacritty `Ctrl+Shift+B`: aramayı aç ve önceki eşleşmeye git.
                if !self.arama_acik {
                    self.arama_acik = true;
                }
                self.arama_git(false);
            }
            Eylem::DizinSecerekYeniSekme => {
                if let Some(secilen) = rfd::FileDialog::new().pick_folder() {
                    let profil = self.varsayilan_profil();
                    self.yeni_sekme_ac(ctx, profil, secilen);
                }
            }
            Eylem::YatayBol => self.bolme_bol(ctx, BolmeYonu::Yatay),
            Eylem::DikeyBol => self.bolme_bol(ctx, BolmeYonu::Dikey),
            Eylem::AkilliBol => {
                let yon = self
                    .sekmeler
                    .get(self.etkin_sekme)
                    .and_then(|s| s.kok.as_ref().and_then(|k| k.son_alan(s.odakli_bolme)))
                    .map_or(BolmeYonu::Dikey, |r| {
                        if r.width() >= r.height() {
                            BolmeYonu::Dikey
                        } else {
                            BolmeYonu::Yatay
                        }
                    });
                self.bolme_bol(ctx, yon);
            }
            Eylem::YaziBuyut => {
                self.ayar.yazi_boyutu = (self.ayar.yazi_boyutu + 1.0).clamp(8.0, 36.0);
            }
            Eylem::YaziKucult => {
                self.ayar.yazi_boyutu = (self.ayar.yazi_boyutu - 1.0).clamp(8.0, 36.0);
            }
            Eylem::YaziSifirla => {
                self.ayar.yazi_boyutu = 13.5;
            }
            _ => {}
        }
    }

    fn klavye_ve_pano_isle(&mut self, ctx: &Context) {
        let modal_acik = self.yapistirma_onayi.is_some()
            || self.ayarlar_acik
            || self.palet_acik
            || self.hakkinda_acik
            || self.yeniden_adlandir_idx.is_some()
            || self.arama_acik;

        // Pencere kapanınca metin kutusunun klavye odağı kalmasın; aksi hâlde
        // egui `Ctrl+B` gibi tuşları gizli TextEdit'e yutar ve uçbirim kısayolu çalışmaz.
        if self.onceki_modal_acik
            && !modal_acik
            && let Some(odak) = ctx.memory(|m| m.focused())
        {
            ctx.memory_mut(|m| m.surrender_focus(odak));
        }
        self.onceki_modal_acik = modal_acik;

        if modal_acik {
            return;
        }

        // 1. Önce çakışmayan uygulama kısayollarını tüket.
        let mut tetiklenen = None;
        for (eylem, birlesim) in self.ayar.kisayollar.eslesmeler() {
            if ctx.input_mut(|i| i.consume_key(birlesim.mods, birlesim.tus)) {
                tetiklenen = Some(eylem);
                break;
            }
        }
        if let Some(e) = tetiklenen {
            self.eylemi_calistir(ctx, e);
            return;
        }

        // 2. Pano yapıştırma olayını yakala (güvenli çok satırlı onay dahil).
        let yapistirilan: Option<String> = ctx.input_mut(|i| {
            let mut bulunan = None;
            i.events.retain(|e| {
                if let Event::Paste(metin) = e {
                    bulunan = Some(metin.clone());
                    false
                } else {
                    true
                }
            });
            bulunan
        });
        if let Some(metin) = yapistirilan {
            self.yapistir_istegi(metin);
            return;
        }

        // 3. Kalan tuş/metin olaylarını etkin PTY'ye gönder (`Ctrl+C`, `Ctrl+W`, `Ctrl+R` vb.).
        let olaylar = ctx.input(|i| i.events.clone());
        let modlar = self
            .etkin_bolme()
            .map_or(TermMode::NONE, |b| *b.term.lock().mode());
        let baytlar = olaylari_vt_yap(&olaylar, modlar);
        if !baytlar.is_empty()
            && let Some(b) = self.etkin_bolme_mut()
        {
            b.yazi_gonder(baytlar);
            self.imlec.sifirla();
        }
    }

    fn tuval_eylemini_uygula(&mut self, ctx: &Context, eylem: TuvalEylemi) {
        match eylem {
            TuvalEylemi::Kopyala => self.eylemi_calistir(ctx, Eylem::Kopyala),
            TuvalEylemi::Yapistir => self.eylemi_calistir(ctx, Eylem::Yapistir),
            TuvalEylemi::TumunuSec => {
                if let Some(b) = self.etkin_bolme() {
                    b.tumunu_sec();
                }
            }
            TuvalEylemi::EkraniTemizle => {
                if let Some(b) = self.etkin_bolme() {
                    b.ekrani_temizle();
                }
            }
            TuvalEylemi::YatayBol => self.eylemi_calistir(ctx, Eylem::YatayBol),
            TuvalEylemi::DikeyBol => self.eylemi_calistir(ctx, Eylem::DikeyBol),
            TuvalEylemi::AyniDizindeYeniSekme(dizin) => {
                let profil = self.varsayilan_profil();
                self.yeni_sekme_ac(ctx, profil, dizin);
            }
            TuvalEylemi::CalismaDizininiDegistir => {
                if let Some(secilen) = rfd::FileDialog::new().pick_folder()
                    && let Some(b) = self.etkin_bolme()
                {
                    let alintili = yolu_alintila(&secilen, b.kabuk_turu());
                    b.yazi_gonder(format!("cd {alintili}\r").into_bytes());
                }
            }
            TuvalEylemi::GezgindeAc(dizin) => {
                if cfg!(windows) {
                    let _ = std::process::Command::new("explorer.exe")
                        .arg(dizin)
                        .spawn();
                }
            }
            TuvalEylemi::YoluPanoyaAl(dizin) => {
                ctx.copy_text(dizin.to_string_lossy().into_owned());
            }
        }
    }

    fn sekme_eylemini_uygula(&mut self, ctx: &Context, eylem: SekmeEylemi) {
        match eylem {
            SekmeEylemi::Sec(idx) if idx < self.sekmeler.len() => {
                self.etkin_sekme = idx;
            }
            SekmeEylemi::Kapat(idx) => {
                self.sekme_kapat(idx);
                if self.sekmeler.is_empty() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            SekmeEylemi::Tasi(a, b) if a < self.sekmeler.len() && b < self.sekmeler.len() => {
                let s = self.sekmeler.remove(a);
                self.sekmeler.insert(b, s);
                self.etkin_sekme = b;
            }
            SekmeEylemi::YeniSekme => self.eylemi_calistir(ctx, Eylem::YeniSekme),
            SekmeEylemi::KabukAc(profil) => {
                let dizin = self.etkin_dizin();
                self.yeni_sekme_ac(ctx, profil, dizin);
            }
            SekmeEylemi::YenidenAdlandirBaslat(idx) if idx < self.sekmeler.len() => {
                self.yeniden_adlandir_tampon = self.sekmeler[idx].gorunen_baslik();
                self.yeniden_adlandir_idx = Some(idx);
            }
            SekmeEylemi::Cogalt(idx) if idx < self.sekmeler.len() => {
                let s = &self.sekmeler[idx];
                let dizin = s
                    .kok
                    .as_ref()
                    .and_then(|k| k.bul(s.odakli_bolme))
                    .map_or_else(|| self.etkin_dizin(), |b| b.calisma_dizini());
                let profil = s.baslangic_kabugu.clone();
                self.yeni_sekme_ac(ctx, profil, dizin);
            }
            SekmeEylemi::SagdakileriKapat(idx) => {
                while self.sekmeler.len() > idx + 1 {
                    self.sekme_kapat(self.sekmeler.len() - 1);
                }
                if self.etkin_sekme > idx {
                    self.etkin_sekme = idx;
                }
            }
            SekmeEylemi::DigerleriniKapat(idx) if idx < self.sekmeler.len() => {
                for i in (0..self.sekmeler.len()).rev() {
                    if i != idx {
                        self.sekme_kapat(i);
                    }
                }
                self.etkin_sekme = 0;
            }
            SekmeEylemi::AyarlarAc => self.eylemi_calistir(ctx, Eylem::Ayarlar),
            SekmeEylemi::BuyrukPaletiAc => self.eylemi_calistir(ctx, Eylem::BuyrukPaleti),
            SekmeEylemi::HakkindaAc => self.hakkinda_acik = true,
            _ => {}
        }
    }

    /// Arama eşleşmeleri arasında ileri/geri gezinir ve görünümü odaklar.
    fn arama_git(&mut self, ileri: bool) {
        let toplam = self.arama_eslesmeleri.len();
        if toplam == 0 {
            return;
        }
        self.arama_etkin_idx = if ileri {
            (self.arama_etkin_idx + 1) % toplam
        } else {
            (self.arama_etkin_idx + toplam - 1) % toplam
        };
        if let Some(b) = self.etkin_bolme()
            && let Some(m) = self.arama_eslesmeleri.get(self.arama_etkin_idx)
        {
            b.gorunume_odaklan(*m.start());
        }
    }

    fn arama_cubugu_ciz(&mut self, ctx: &Context, palet: &TasarimPaleti) {
        if !self.arama_acik {
            return;
        }
        let mut kapansin = false;
        Window::new("Geçmişte Ara")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::RIGHT_TOP, vec2(-18.0, 52.0))
            .default_width(300.0)
            .rol(Rol::Acilir)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Arama kimliği: nazar boncuğu ("göz") — temalarda tutarlı.
                    let _ = kilim_tema::boncuk_dugme(ui, kilim_tema::Boncuk::Nazar, "", 18.0);
                    let r = ui.add(
                        TextEdit::singleline(&mut self.arama_sorgu)
                            .hint_text("Uçbirimde ara…")
                            .desired_width(160.0),
                    );
                    r.request_focus();
                    if r.changed() {
                        let eslesmeler = self
                            .etkin_bolme()
                            .map(|b| b.ara(&self.arama_sorgu))
                            .unwrap_or_default();
                        self.arama_eslesmeleri = eslesmeler;
                        self.arama_etkin_idx = 0;
                        if let Some(ilk) = self.arama_eslesmeleri.first().map(|m| *m.start())
                            && let Some(b) = self.etkin_bolme()
                        {
                            b.gorunume_odaklan(ilk);
                        }
                    }

                    let toplam = self.arama_eslesmeleri.len();
                    let goster = if toplam == 0 {
                        "0/0".to_string()
                    } else {
                        format!("{}/{}", self.arama_etkin_idx + 1, toplam)
                    };
                    ui.label(RichText::new(goster).size(11.5).color(palet.soluk));

                    if ui.small_button("↑").clicked() {
                        self.arama_git(false);
                    }
                    if ui.small_button("↓").clicked() {
                        self.arama_git(true);
                    }
                    if kapatma_boncugu(ui, "gecmis-arama-kapat", "Aramayı kapat").clicked()
                        || ui.input(|i| i.key_pressed(Key::Escape))
                    {
                        kapansin = true;
                    }
                });
            });
        if kapansin {
            self.arama_acik = false;
            self.arama_eslesmeleri.clear();
        }
    }

    /// Ayarlardaki köprü tercihini çalışan durumla eşitler ve bölme kaydını tazeler.
    ///
    /// Kayıt en çok 250 ms'de bir yenilenir: her karede bölme başlıklarını ve
    /// çalışma dizinlerini yeniden toplamak gereksiz ayırma olurdu, köprü tarafı
    /// için 250 ms gecikme ise önemsizdir.
    fn kopru_durumunu_esitle(&mut self) {
        if self.ayar.kopru_etkin && self.kopru.is_none() {
            match KopruDurumu::baslat() {
                Ok(k) => {
                    self.ayar_durum_mesaji =
                        Some(format!("Komut köprüsü açık: 127.0.0.1:{}", k.port()));
                    self.kopru = Some(k);
                    self.kopru_son_tazeleme = None;
                }
                Err(e) => {
                    // Açılamıyorsa her karede yeniden denemeyelim.
                    self.ayar.kopru_etkin = false;
                    self.ayar_durum_mesaji = Some(format!("Komut köprüsü açılamadı: {e}"));
                    let _ = self.ayar.kaydet();
                }
            }
        } else if !self.ayar.kopru_etkin && self.kopru.is_some() {
            self.kopru = None;
            self.kopru_son_tazeleme = None;
        }

        let Some(kopru) = &self.kopru else { return };
        let simdi = std::time::Instant::now();
        let tazele = self
            .kopru_son_tazeleme
            .is_none_or(|t| simdi.duration_since(t).as_millis() >= 250);
        if tazele {
            kopru.kayit().yenile(taniticilari_topla(&self.sekmeler));
            self.kopru_son_tazeleme = Some(simdi);
        }
    }
}

impl KilimUygulama for UcbirimUygulamasi {
    fn tercih(&self) -> &TemaTercihi {
        &self.tercih
    }

    fn tercih_mut(&mut self) -> &mut TemaTercihi {
        &mut self.tercih
    }

    fn ust_cubuk(&mut self, ui: &mut Ui, denetim: &mut PencereDenetimi) {
        let palet = TasarimPaleti::baglamdan(ui.ctx());
        if let Some(eylem) = sekme_cubugunu_ciz(
            ui,
            &self.sekmeler,
            self.etkin_sekme,
            &self.profiller,
            self.ayar.sekme_kenarlik_rengi,
            &palet,
            denetim,
            &mut self.suruklenen_sekme,
        ) {
            let ctx = ui.ctx().clone();
            self.sekme_eylemini_uygula(&ctx, eylem);
        }
    }

    fn govde(&mut self, ui: &mut Ui, _denetim: &mut PencereDenetimi) {
        let ctx = ui.ctx().clone();
        self.devralmalari_ac(&ctx);
        self.cikan_sekmeleri_temizle(&ctx);
        self.kopru_durumunu_esitle();
        self.klavye_ve_pano_isle(&ctx);

        let palet = TasarimPaleti::baglamdan(&ctx);
        let mut tuval_eylemi = None;

        if let Some(sekme) = self.sekmeler.get_mut(self.etkin_sekme)
            && let Some(kok) = sekme.kok.as_mut()
        {
            Frame::NONE.show(ui, |ui| {
                bolme_agacini_ciz(
                    ui,
                    kok,
                    &mut sekme.odakli_bolme,
                    &self.ayar,
                    &palet,
                    &mut self.imlec,
                    &self.arama_eslesmeleri,
                    if self.arama_eslesmeleri.is_empty() {
                        None
                    } else {
                        Some(self.arama_etkin_idx)
                    },
                    &mut tuval_eylemi,
                );
            });
        }

        if let Some(e) = tuval_eylemi {
            self.tuval_eylemini_uygula(&ctx, e);
        }

        // Yardımcı pencereler
        if let Some(analiz) = self.yapistirma_onayi.clone()
            && let Some(karar) = yapistirma_onayi_ciz(&ctx, &analiz, &palet)
        {
            self.yapistirma_onayi = None;
            match karar {
                YapistirmaKarari::Iptal => {}
                YapistirmaKarari::OlduguGibi(m) => self.pty_yapistir(&m),
                YapistirmaKarari::TekSatir(m) => self.pty_yapistir(&m),
            }
        }

        if self.palet_acik
            && let Some(secim) =
                buyruk_paleti_ciz(&ctx, &mut self.palet_sorgu, &self.profiller, &palet)
        {
            self.palet_acik = false;
            match secim {
                PaletSecimi::Eylem(e) => self.eylemi_calistir(&ctx, e),
                PaletSecimi::Kabuk(p) => {
                    let dizin = self.etkin_dizin();
                    self.yeni_sekme_ac(&ctx, p, dizin);
                }
                PaletSecimi::YenidenAdlandir => {
                    if self.etkin_sekme < self.sekmeler.len() {
                        self.yeniden_adlandir_tampon =
                            self.sekmeler[self.etkin_sekme].gorunen_baslik();
                        self.yeniden_adlandir_idx = Some(self.etkin_sekme);
                    }
                }
                PaletSecimi::Kapat => {}
            }
        }

        if self.ayarlar_acik {
            let onceki_yazi = self.ayar.yazi_tipi.clone();
            let mut acik = self.ayarlar_acik;
            let degisti = ayarlar_penceresi_ciz(
                &ctx,
                &mut acik,
                &mut self.ayar,
                &mut self.tercih,
                &self.profiller,
                &palet,
                &mut self.ayar_durum_mesaji,
            );
            self.ayarlar_acik = acik;
            if degisti && self.ayar.yazi_tipi != onceki_yazi {
                yazilari_kur(&ctx, &self.ayar.yazi_tipi);
            }
        }

        if self.hakkinda_acik {
            let mut acik = self.hakkinda_acik;
            hakkinda_penceresi_ciz(&ctx, &mut acik, &self.gpu_ozet, &palet);
            self.hakkinda_acik = acik;
        }

        if let Some(idx) = self.yeniden_adlandir_idx
            && let Some(karar) =
                yeniden_adlandir_penceresi_ciz(&ctx, &mut self.yeniden_adlandir_tampon, &palet)
        {
            self.yeniden_adlandir_idx = None;
            if let Some(yeni_ad) = karar
                && let Some(s) = self.sekmeler.get_mut(idx)
            {
                let t = yeni_ad.trim().to_string();
                s.ozel_ad = (!t.is_empty()).then_some(t);
            }
        }

        self.arama_cubugu_ciz(&ctx, &palet);
    }

    fn kapatma_istegi(&mut self, _ctx: &Context) -> KapatmaKarari {
        for i in (0..self.sekmeler.len()).rev() {
            self.sekme_kapat(i);
        }
        KapatmaKarari::Kapat
    }
}

/// `--dizin <yol>` argümanı geçerli bir dizinse onu döndürür.
fn komut_satiri_dizini() -> Option<PathBuf> {
    let mut argumanlar = std::env::args_os().skip(1);
    while let Some(a) = argumanlar.next() {
        if a == "--dizin" {
            // Gezgin `"%V"` ile sürücü kökünü `C:\"` biçiminde geçirebilir; sondaki tırnağı at.
            let ham = argumanlar
                .next()?
                .to_string_lossy()
                .trim_end_matches('"')
                .to_string();
            let yol = PathBuf::from(ham);
            return yol.is_dir().then_some(yol);
        }
    }
    None
}
