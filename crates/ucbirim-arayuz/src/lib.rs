//! `ucbirim-arayuz`: Sekmeli, bölünmüş ve Kilim temalı uçbirim uygulaması.

mod claude_oturumu;
mod cok_pencere;
mod devralma;
mod dikte;
mod geri_ac;
mod is_bildirimi;
mod klavye;
pub mod kopru;
mod pano_gorseli;
mod pencere_durumu;
pub mod pencereler;
pub mod sekme_cubugu;
mod yazma;

use cok_pencere::{BirakmaHedefi, EkPencereDurumu};
use egui::{
    Context, Event, Frame, Key, RichText, TextEdit, Ui, ViewportCommand, ViewportId, Window, vec2,
};
use kilim_pencere::{
    EkPencere, KapatmaKarari, KilimUygulama, PencereDenetimi, TasarimPaleti, Tepsi, TepsiOlayi,
    bagdastirici_ozeti, birakilanlari_al,
};
use kilim_tema::{Rol, RolVer, TemaTercihi, Varyant};
use klavye::{KlavyeGirdisi, kisayol_harflerini_at, klavye_girdisi};
use kopru::{KopruDurumu, taniticilari_topla};
use pencereler::{
    PaletSecimi, YapistirmaKarari, YerImiSecimi, ayarlar_penceresi_ciz, buyruk_paleti_ciz,
    dizin_yer_imleri_ciz, hakkinda_penceresi_ciz, kapatma_boncugu, yapistirma_onayi_ciz,
    yeniden_adlandir_penceresi_ciz,
};
use sekme_cubugu::{Sekme, SekmeEylemi, dizelge_istegi, sekme_cubugunu_ciz};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use ucbirim_ayar::{ArayuzDili, Ayarlar, DizinYerImleri, Eylem, TusBirlesimi};
use ucbirim_cekirdek::alacritty_terminal::term::TermMode;
use ucbirim_cekirdek::alacritty_terminal::term::search::Match;
use ucbirim_cekirdek::{
    BolmeOturumu, KabukProfili, YapistirmaAnalizi, koseli_yapistirma_metni,
    kurulu_kabuklari_algila, pencere_boyutu, powershell_ekleme_metni, powershell_isteminde_mi,
    soluk_oneri, yapistirma_analiz_et, yolu_alintila,
};
use ucbirim_tuval::{
    BolmeDugumu, BolmeYonu, ImlecDurumu, TuvalEylemi, bolme_agacini_ciz, dugumu_bol, dugumu_kapat,
    olaylari_vt_yap, yazilari_kur,
};
use yazma::{YazmaEylemi, YazmaSatiri, gonderme_tusu_mu, metin_girdisi_mi};

pub const TEMA_ADI: &str = "kilim-ucbirim";

/// Yeni sekme nereye konsun?
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SekmeYeri {
    Onde,
    Arkada,
    Gizli,
}

#[cfg(all(test, windows))]
mod klavye_sinamasi {
    use super::*;
    use egui::{Modifiers, RawInput};

    pub(crate) fn bas(tus: Key, mods: Modifiers) -> Event {
        Event::Key {
            key: tus,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: mods,
        }
    }

    #[test]
    fn ayni_karede_sekme_eylemleri_gelis_sirasiyla_islenir() {
        let ctx = Context::default();
        let cc = kilim_pencere::eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = UcbirimUygulamasi::yeni(&cc);
        app.ayar.kisayollar = Default::default();
        let ilk = app.sekmeler[0].id;
        app.eylemi_calistir(&ctx, Eylem::YeniSekme);
        assert_eq!(app.sekmeler.len(), 2);
        app.etkin_sekme = 0;
        ctx.run_ui(
            RawInput {
                events: vec![
                    bas(Key::Num2, Modifiers::CTRL),
                    bas(Key::Tab, Modifiers::CTRL),
                ],
                ..Default::default()
            },
            |ui| app.klavye_ve_pano_isle(ui.ctx()),
        )
        .textures_delta
        .clear();
        assert_eq!(app.sekmeler[app.etkin_sekme].id, ilk);
    }

    #[test]
    fn yer_imi_kabuk_profilinin_baslangic_dizininden_onceliklidir() {
        let ctx = Context::default();
        let cc = kilim_pencere::eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = UcbirimUygulamasi::yeni(&cc);
        let mut profil = app.varsayilan_profil();
        let hedef = std::env::temp_dir();
        let baska = std::env::current_dir().unwrap();
        assert_ne!(hedef, baska);
        profil.baslangic_dizini = Some(baska);
        profil.varsayilan_mi = true;
        app.profiller = vec![profil];
        let onceki = app.sekmeler.len();
        app.yer_imleri_acik = true;
        app.yer_iminde_sekme_ac(&ctx, hedef.clone());
        assert_eq!(app.sekmeler.len(), onceki + 1);
        assert_eq!(app.etkin_bolme().unwrap().calisma_dizini(), hedef);
        assert!(!app.yer_imleri_acik);
    }

    #[test]
    fn ayarlar_acildiktan_sonraki_tus_terminalde_islenmez() {
        let ctx = Context::default();
        let cc = kilim_pencere::eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = UcbirimUygulamasi::yeni(&cc);
        app.ayar.kisayollar = Default::default();
        ctx.run_ui(
            RawInput {
                events: vec![
                    bas(Key::Comma, Modifiers::CTRL),
                    Event::Text("İŞIK".into()),
                    bas(Key::T, Modifiers::CTRL | Modifiers::SHIFT),
                ],
                ..Default::default()
            },
            |ui| {
                app.klavye_ve_pano_isle(ui.ctx());
                assert!(ui.input(|i| i.events.is_empty()));
            },
        )
        .textures_delta
        .clear();
        assert!(app.ayarlar_acik);
        assert_eq!(app.sekmeler.len(), 1);
    }
}

pub struct UcbirimUygulamasi {
    tercih: TemaTercihi,
    ayar: Ayarlar,
    profiller: Vec<KabukProfili>,
    sekmeler: Vec<Sekme>,
    /// Çalışan ama şeritte görünmeyen sekmeler; `etkin_sekme` bunları hiç göstermez.
    gizli_sekmeler: Vec<Sekme>,
    etkin_sekme: usize,
    sonraki_id: u64,
    imlec: ImlecDurumu,
    suruklenen_sekme: Option<usize>,
    /// Şeritteki sekmelerin yatay ortaları; başka pencereden bırakılan sekmenin sırası için.
    sekme_ortalari: Vec<f32>,
    gpu_ozet: String,
    yer_imleri: DizinYerImleri,
    yer_imleri_acik: bool,
    yer_imleri_mesaj: Option<String>,

    yapistirma_onayi: Option<(u64, YapistirmaAnalizi)>,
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

    yazma: YazmaSatiri,
    /// Yapıştırmanın ardından gönderilecek Enter: hangi bölmeye, ne zaman.
    bekleyen_enter: Option<(u64, Instant)>,
    bildirim: Option<(String, Instant)>,
    tepsi: Option<Tepsi>,
    /// Son tepsi bildiriminin anlattığı sekme; tıklanınca ona geçilir.
    balon_sekmesi: Option<u64>,
    /// Tepsi menüsünün yazıldığı dil; dil değişince menü yenilenir.
    tepsi_dili: Option<ArayuzDili>,
    /// Kurulamayan tepsi her karede yeniden denenmesin.
    tepsi_denendi: bool,
    /// Tepsiden "Çık" seçildi: kapatma tepsiye gizlemeye dönüşmesin.
    cikis_istendi: bool,
    hafiza: geri_ac::SekmeHafizasi,

    /// Ana pencere dışındaki pencereler; bkz. [`cok_pencere`].
    ek_pencereler: Vec<EkPencereDurumu>,
    /// Durumu şu an alanlarda olan ek pencere; `None`: ana pencere.
    cizilen: Option<usize>,
    son_pencere_no: u32,
    /// Klavye odağındaki Kilim penceresi.
    odakli: Option<ViewportId>,
    /// Pencereler, en son odaklanandan başlayarak.
    odak_sirasi: Vec<ViewportId>,
    /// Tepsiye alınan ya da boş kaldığı için gizlenen pencereler.
    gizlenen: std::collections::HashSet<ViewportId>,
    /// Sürüklenen sekmenin çıktığı pencere ve bırakılırsa gideceği yer.
    birakma: Option<(ViewportId, BirakmaHedefi)>,
    tasinan: Option<cok_pencere::TasinanSekme>,
}

impl UcbirimUygulamasi {
    /// Sekmeleri ne geri açan ne kaydeden pencere; bkz. [`Self::hatirlayan`].
    pub fn yeni(cc: &kilim_pencere::eframe::CreationContext<'_>) -> Self {
        let mut app = Self::kur(cc);
        app.ilk_sekmeler(&cc.egui_ctx);
        app
    }

    fn kur(cc: &kilim_pencere::eframe::CreationContext<'_>) -> Self {
        let varsayilan_tercih = TemaTercihi::varsayilan(Varyant::CamGobegiAltin);
        let tercih = TemaTercihi::yukle(TEMA_ADI, varsayilan_tercih);
        let mut ayar = Ayarlar::yukle();
        ayar.sinirlari_duzelt();
        ayar.arayuz_dili.baglama_kur(&cc.egui_ctx);

        yazilari_kur(&cc.egui_ctx, &ayar.yazi_tipi);

        let profiller =
            kurulu_kabuklari_algila(&ayar.ozel_kabuklar, ayar.varsayilan_kabuk.as_deref());
        let gpu_ozet = bagdastirici_ozeti(cc.wgpu_render_state.as_ref());

        devralma::uyandirici_kur(&cc.egui_ctx);
        Self {
            tercih,
            ayar,
            profiller,
            sekmeler: Vec::new(),
            gizli_sekmeler: Vec::new(),
            etkin_sekme: 0,
            sonraki_id: 1,
            imlec: ImlecDurumu::default(),
            suruklenen_sekme: None,
            sekme_ortalari: Vec::new(),
            gpu_ozet,
            yer_imleri: DizinYerImleri::default(),
            yer_imleri_acik: false,
            yer_imleri_mesaj: None,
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
            yazma: YazmaSatiri::default(),
            bekleyen_enter: None,
            bildirim: None,
            tepsi: None,
            balon_sekmesi: None,
            tepsi_dili: None,
            tepsi_denendi: false,
            cikis_istendi: false,
            hafiza: Default::default(),
            ek_pencereler: Vec::new(),
            cizilen: None,
            son_pencere_no: 1,
            odakli: None,
            odak_sirasi: Vec::new(),
            gizlenen: Default::default(),
            birakma: None,
            tasinan: None,
        }
    }

    fn ilk_sekmeler(&mut self, ctx: &Context) {
        if devralma::gomulu_baslatildi() {
            // COM devri için açıldı: varsayılan kabuk yerine gelen konsolu bekle.
            self.devralma_bekleme =
                Some(std::time::Instant::now() + devralma::ILK_DEVRALMA_BEKLEME);
        } else {
            // `kilim-ucbirim --dizin <yol>` (Gezgin'de "Kilim'de aç") ayardaki dizinden önce gelir.
            self.acilis_sekmeleri(ctx, komut_satiri_dizini());
        }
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
        self.sekme_ekle(oturum, profil, SekmeYeri::Onde);
    }

    fn sekme_ekle(&mut self, oturum: BolmeOturumu, profil: KabukProfili, yer: SekmeYeri) {
        self.hafiza.cikisla_bosaldi = false;
        let bolme_id = oturum.id;
        let sekme_id = self.sonraki_kimlik();
        let sekme = Sekme {
            id: sekme_id,
            ozel_ad: None,
            gecici_ad: None,
            kok: Some(BolmeDugumu::yaprak(oturum)),
            odakli_bolme: bolme_id,
            baslangic_kabugu: profil,
        };
        if yer == SekmeYeri::Gizli {
            self.gizli_sekmeler.push(sekme);
            return;
        }
        self.sekmeler.push(sekme);
        if yer == SekmeYeri::Onde {
            self.etkin_sekme = self.sekmeler.len() - 1;
        }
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
                self.etkin_sekme = self.etkin_sekme.min(self.sekmeler.len().saturating_sub(1));
                self.sekme_kalmadiysa(ctx);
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
        let kapandi = !kapanacak.is_empty();
        for i in kapanacak.into_iter().rev() {
            self.sekme_kapat(i);
        }
        self.hafiza.cikisla_bosaldi |=
            kapandi && self.sekmeler.is_empty() && !self.baska_pencerede_sekme_var();
        self.gizli_sekmeler
            .retain(|s| !s.kok.as_ref().is_some_and(BolmeDugumu::cikti_mi_hepsi));
        if !self.devralma_bekleniyor() {
            self.sekme_kalmadiysa(ctx);
        }
    }

    fn yapistir_istegi(&mut self, metin: String) {
        if metin.is_empty() {
            return;
        }
        let analiz = yapistirma_analiz_et(&metin, self.ayar.cok_satirli_yapistirma_onayi);
        if analiz.onay_gerekli {
            if let Some(bolme) = self.etkin_bolme() {
                self.yapistirma_onayi = Some((bolme.id, analiz));
            }
        } else {
            self.pty_yapistir(&metin);
        }
    }

    fn pty_yapistir(&mut self, metin: &str) {
        if let Some(b) = self.etkin_bolme_mut() {
            let bracketed = b.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
            if bracketed {
                // Tek yazışta gitsin: işaretler metinden ayrı ulaşırsa kabuk onları yazı sanabilir.
                let metin = koseli_yapistirma_metni(metin);
                b.yazi_gonder(format!("\x1b[200~{metin}\x1b[201~").into_bytes());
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
                self.secimi_kopyala(ctx);
            }
            Eylem::YazmaSatiri => {
                if !self.ayar.yazma_satiri {
                    self.yazma_satirini_ac(ctx, true);
                } else if self.yazma.odakta {
                    self.yazma.odagi_birak(ctx);
                } else {
                    self.yazma.odaklan();
                }
            }
            Eylem::Dikte => {
                if !self.ayar.yazma_satiri {
                    self.yazma_satirini_ac(ctx, true);
                }
                self.dikteyi_degistir(ctx);
            }
            Eylem::GizliSekmeleriGoster => self.gizlileri_goster(),
            Eylem::Yapistir => self.yapistir(ctx),
            Eylem::BuyrukPaleti => {
                self.palet_acik = !self.palet_acik;
                self.palet_sorgu.clear();
            }
            Eylem::Ayarlar => {
                self.ayarlar_acik = !self.ayarlar_acik;
                self.ayar_durum_mesaji = None;
            }
            Eylem::Hakkinda => self.hakkinda_acik = true,
            Eylem::KabukDizelgesi => {
                let istek = dizelge_istegi(ctx);
                ctx.data_mut(|d| d.insert_temp(istek, true));
                ctx.request_repaint();
            }
            Eylem::SonrakiBolme | Eylem::OncekiBolme => {
                if let Some(sekme) = self.sekmeler.get_mut(self.etkin_sekme)
                    && let Some(kok) = &sekme.kok
                {
                    let mut idler = Vec::new();
                    kok.tum_id_ler(&mut idler);
                    if let Some(i) = idler.iter().position(|id| *id == sekme.odakli_bolme) {
                        let fark = if eylem == Eylem::SonrakiBolme {
                            1
                        } else {
                            idler.len() - 1
                        };
                        sekme.odakli_bolme = idler[(i + fark) % idler.len()];
                    }
                }
            }
            Eylem::YenidenAdlandir => self
                .sekme_eylemini_uygula(ctx, SekmeEylemi::YenidenAdlandirBaslat(self.etkin_sekme)),
            Eylem::SekmeCogalt => {
                self.sekme_eylemini_uygula(ctx, SekmeEylemi::Cogalt(self.etkin_sekme))
            }
            Eylem::SekmeKapat => {
                self.sekme_eylemini_uygula(ctx, SekmeEylemi::Kapat(self.etkin_sekme))
            }
            Eylem::SagdakileriKapat => {
                self.sekme_eylemini_uygula(ctx, SekmeEylemi::SagdakileriKapat(self.etkin_sekme))
            }
            Eylem::DigerleriniKapat => {
                self.sekme_eylemini_uygula(ctx, SekmeEylemi::DigerleriniKapat(self.etkin_sekme))
            }
            Eylem::SekmeyiSolaTasi => {
                if let Some(hedef) = self.etkin_sekme.checked_sub(1) {
                    self.sekme_eylemini_uygula(ctx, SekmeEylemi::Tasi(self.etkin_sekme, hedef));
                }
            }
            Eylem::SekmeyiSagaTasi => {
                if let Some(hedef) = self.etkin_sekme.checked_add(1) {
                    self.sekme_eylemini_uygula(ctx, SekmeEylemi::Tasi(self.etkin_sekme, hedef));
                }
            }
            Eylem::SekmeyiAyir => self.sekmeyi_pencereye_al(ctx, self.etkin_sekme, None),
            Eylem::TumunuSec => self.tuval_eylemini_uygula(ctx, TuvalEylemi::TumunuSec),
            Eylem::EkraniTemizle => self.tuval_eylemini_uygula(ctx, TuvalEylemi::EkraniTemizle),
            Eylem::DizinDegistir => {
                self.tuval_eylemini_uygula(ctx, TuvalEylemi::CalismaDizininiDegistir)
            }
            Eylem::GezgindeAc => {
                self.tuval_eylemini_uygula(ctx, TuvalEylemi::GezgindeAc(self.etkin_dizin()))
            }
            Eylem::DizinYoluKopyala => {
                self.tuval_eylemini_uygula(ctx, TuvalEylemi::YoluPanoyaAl(self.etkin_dizin()))
            }
            Eylem::DizinYerImleri => self.yer_imlerini_ac(),
            Eylem::DiziniYerImineEkle => {
                if let Some(bolme) = self.etkin_bolme() {
                    self.yer_imini_guncelle(bolme.calisma_dizini(), true);
                }
            }
            Eylem::UstDizineGec => {
                if let Some(b) = self.etkin_bolme()
                    && let Some(ust) = b.calisma_dizini().parent()
                {
                    let yol = yolu_alintila(ust, b.kabuk_turu());
                    b.yazi_gonder(format!("cd {yol}\r").into_bytes());
                }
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

    fn modal_acik_mi(&self) -> bool {
        self.yapistirma_onayi.is_some()
            || self.yer_imleri_acik
            || self.ayarlar_acik
            || self.palet_acik
            || self.hakkinda_acik
            || self.yeniden_adlandir_idx.is_some()
            || self.arama_acik
    }

    fn klavye_ve_pano_isle(&mut self, ctx: &Context) {
        // Odak bu arada değiştiyse ertelenen gönderme düşer; taslak yerinde kalır.
        let ertelenen = std::mem::take(&mut self.yazma.ertelenen);
        let modal_acik = self.modal_acik_mi();

        // Pencere kapanınca metin kutusunun klavye odağı kalmasın; aksi hâlde
        // egui `Ctrl+B` gibi tuşları gizli TextEdit'e yutar ve uçbirim kısayolu çalışmaz.
        if self.onceki_modal_acik
            && !modal_acik
            && let Some(odak) = ctx.memory(|m| m.focused())
        {
            ctx.memory_mut(|m| m.surrender_focus(odak));
        }
        self.onceki_modal_acik = modal_acik;

        if modal_acik || egui::Popup::is_any_open(ctx) {
            return;
        }

        let kisayollar = self.ayar.kisayollar.eslesmeler();
        if self.ayar.yazma_satiri && self.yazma.odakta {
            self.yazma_klavyesini_isle(ctx, &kisayollar, ertelenen);
            return;
        }

        let olaylar = ctx.input_mut(|i| {
            let (klavye, diger): (Vec<_>, Vec<_>) =
                std::mem::take(&mut i.events).into_iter().partition(|o| {
                    matches!(
                        o,
                        Event::Key { pressed: true, .. }
                            | Event::Text(_)
                            | Event::Paste(_)
                            | Event::PasteImage(_)
                    )
                });
            i.events = diger;
            klavye
        });
        let mut terminal = Vec::new();
        for olay in kisayol_harflerini_at(olaylar, &kisayollar) {
            match klavye_girdisi(olay, &kisayollar) {
                KlavyeGirdisi::Terminal(olay) => terminal.push(olay),
                KlavyeGirdisi::Yoksay => continue,
                KlavyeGirdisi::Eylem(eylem) => {
                    self.terminal_girdisi_gonder(&terminal);
                    terminal.clear();
                    self.eylemi_calistir(ctx, eylem);
                    // Dizelge sonraki başlık çiziminde açılır; bu karenin geri kalanı PTY'ye gitmemeli.
                    if eylem == Eylem::KabukDizelgesi || self.modal_acik_mi() {
                        return;
                    }
                }
                KlavyeGirdisi::Yapistir(metin) => {
                    self.terminal_girdisi_gonder(&terminal);
                    terminal.clear();
                    self.yapistir_istegi(metin);
                    if self.modal_acik_mi() {
                        return;
                    }
                }
                KlavyeGirdisi::Gorsel(gorsel) => {
                    self.terminal_girdisi_gonder(&terminal);
                    terminal.clear();
                    if let Some(yol) = self.gorseli_yola_cevir(&gorsel) {
                        self.pty_yapistir(&yol);
                    }
                }
            }
        }
        self.terminal_girdisi_gonder(&terminal);
    }

    /// Odak yazma satırındayken: uygulama kısayolları çalışır, gerisi metin kutusuna kalır,
    /// uçbirime hiçbir tuş gitmez.
    fn yazma_klavyesini_isle(
        &mut self,
        ctx: &Context,
        kisayollar: &[(Eylem, TusBirlesimi)],
        ertelenen: Vec<Event>,
    ) {
        let mut kutuya = Vec::new();
        let yeni = ctx.input_mut(|i| std::mem::take(&mut i.events));
        let yeni = kisayol_harflerini_at(yeni, kisayollar);
        let mut olaylar = ertelenen.into_iter().chain(yeni);
        while let Some(olay) = olaylar.next() {
            // Kutu önceki girdiyi bu karenin çiziminde alır; gönderme ondan sonraya kalır.
            if gonderme_tusu_mu(&olay) && kutuya.iter().any(metin_girdisi_mi) {
                self.yazma.ertelenen = std::iter::once(olay).chain(olaylar).collect();
                ctx.request_repaint();
                break;
            }
            match klavye_girdisi(olay, kisayollar) {
                KlavyeGirdisi::Eylem(Eylem::Yapistir) => {
                    kutuya.extend(self.kutuya_yapistir(ctx));
                }
                KlavyeGirdisi::Eylem(eylem) => self.eylemi_calistir(ctx, eylem),
                KlavyeGirdisi::Yoksay => {}
                KlavyeGirdisi::Yapistir(metin) => kutuya.push(Event::Paste(metin)),
                KlavyeGirdisi::Gorsel(gorsel) => {
                    if let Some(yol) = self.gorseli_yola_cevir(&gorsel) {
                        kutuya.push(Event::Paste(yol));
                    }
                }
                KlavyeGirdisi::Terminal(olay) => match self.yazma.olay(olay) {
                    Ok(olay) => kutuya.push(olay),
                    Err(Some(YazmaEylemi::PanoIste)) => kutuya.extend(self.kutuya_yapistir(ctx)),
                    Err(Some(eylem)) => self.yazma_eylemini_uygula(ctx, eylem),
                    Err(None) => {}
                },
            }
        }
        ctx.input_mut(|i| i.events = kutuya);
    }

    fn terminal_girdisi_gonder(&mut self, olaylar: &[Event]) {
        if olaylar.is_empty() {
            return;
        }
        let modlar = self
            .etkin_bolme()
            .map_or(TermMode::NONE, |b| *b.term.lock().mode());
        let baytlar = olaylari_vt_yap(olaylar, modlar);
        if !baytlar.is_empty()
            && let Some(b) = self.etkin_bolme_mut()
        {
            if baytlar.contains(&b'\r') {
                b.komut_izle();
            }
            b.yazi_gonder(baytlar);
            self.imlec.sifirla();
        }
    }

    fn yer_imlerini_ac(&mut self) {
        self.yer_imleri_acik = true;
        self.yer_imleri_mesaj = match DizinYerImleri::yukle() {
            Ok(liste) => {
                self.yer_imleri = liste;
                None
            }
            Err(e) => Some(format!(
                "{}: {e}",
                self.ayar
                    .arayuz_dili
                    .metin("Yer imleri okunamadı", "Could not read bookmarks")
            )),
        };
    }

    fn yer_imini_guncelle(&mut self, dizin: PathBuf, ekle: bool) {
        self.yer_imlerini_ac();
        if ekle && (!dizin.is_absolute() || !dizin.is_dir()) {
            self.yer_imleri_mesaj = Some(format!(
                "{}: {}",
                self.ayar.arayuz_dili.metin(
                    "Erişilebilir bir dizin değil",
                    "Not an accessible directory"
                ),
                dizin.display()
            ));
            return;
        }
        self.yer_imleri_mesaj = match DizinYerImleri::guncelle(&dizin, ekle) {
            Ok(liste) => {
                self.yer_imleri = liste;
                Some(
                    if ekle {
                        self.ayar
                            .arayuz_dili
                            .metin("Dizin kayıtlı.", "Directory saved.")
                    } else {
                        self.ayar
                            .arayuz_dili
                            .metin("Yer imi kaldırıldı.", "Bookmark removed.")
                    }
                    .into(),
                )
            }
            Err(e) => Some(format!(
                "{}: {e}",
                self.ayar
                    .arayuz_dili
                    .metin("Yer imleri kaydedilemedi", "Could not save bookmarks")
            )),
        };
    }

    fn yer_iminde_sekme_ac(&mut self, ctx: &Context, dizin: PathBuf) {
        if !dizin.is_absolute() || !dizin.is_dir() {
            self.yer_imleri_mesaj = Some(format!(
                "{}: {}",
                self.ayar
                    .arayuz_dili
                    .metin("Dizine erişilemiyor", "Directory is unavailable"),
                dizin.display()
            ));
            return;
        }
        let mut profil = self.varsayilan_profil();
        // Yer imi, kabuk profilindeki varsayılan başlangıç dizininden önceliklidir.
        profil.baslangic_dizini = None;
        let onceki = self.sekmeler.len();
        let etiket = dizin.display().to_string();
        self.yeni_sekme_ac(ctx, profil, dizin);
        if self.sekmeler.len() > onceki {
            self.yer_imleri_acik = false;
        } else {
            self.yer_imleri_mesaj = Some(format!(
                "{}: {etiket}",
                self.ayar.arayuz_dili.metin(
                    "Bu dizinde oturum başlatılamadı",
                    "Could not start a session in this directory"
                )
            ));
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
                    #[expect(
                        clippy::let_underscore_must_use,
                        reason = "Gezgin açılmazsa kullanıcı bunu doğrudan görür; gösterilecek genel uyarı alanı yok"
                    )]
                    let _ = std::process::Command::new("explorer.exe")
                        .arg(dizin)
                        .spawn();
                }
            }
            TuvalEylemi::YoluPanoyaAl(dizin) => {
                ctx.copy_text(dizin.to_string_lossy().into_owned());
            }
            TuvalEylemi::DizinYerImleriniAc => self.yer_imlerini_ac(),
            TuvalEylemi::DiziniYerImineEkle(dizin) => self.yer_imini_guncelle(dizin, true),
            TuvalEylemi::SecimBitti if self.ayar.secince_kopyala => self.secimi_kopyala(ctx),
            TuvalEylemi::SecimBitti => {}
            TuvalEylemi::YazmaSatiriDegistir => {
                self.yazma_satirini_ac(ctx, !self.ayar.yazma_satiri);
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
                self.sekme_kalmadiysa(ctx);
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
            SekmeEylemi::Gizle(idx) => self.sekmeyi_gizle(idx),
            SekmeEylemi::GizliyiGoster(idx) => self.gizliyi_goster(idx),
            SekmeEylemi::GizlileriGoster => self.gizlileri_goster(),
            SekmeEylemi::PencereyeAl(idx, hedef) => self.sekmeyi_pencereye_al(ctx, idx, hedef),
            SekmeEylemi::AyarlarAc => self.eylemi_calistir(ctx, Eylem::Ayarlar),
            SekmeEylemi::BuyrukPaletiAc => self.eylemi_calistir(ctx, Eylem::BuyrukPaleti),
            SekmeEylemi::HakkindaAc => self.eylemi_calistir(ctx, Eylem::Hakkinda),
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
        let dil = self.ayar.arayuz_dili;
        let mut kapansin = false;
        let arama_onceki = ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, Key::Enter));
        let arama_sonraki =
            !arama_onceki && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
        Window::new(dil.metin("Geçmişte Ara", "Search History"))
            .id(egui::Id::unique("ucbirim-gecmis-arama"))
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
                            .hint_text(dil.metin("Uçbirimde ara…", "Search terminal…"))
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

                    if ui
                        .small_button("↑")
                        .on_hover_text(dil.metin(
                            "Önceki eşleşme (Shift+Enter)",
                            "Previous match (Shift+Enter)",
                        ))
                        .clicked()
                        || arama_onceki
                    {
                        self.arama_git(false);
                    }
                    if ui
                        .small_button("↓")
                        .on_hover_text(dil.metin("Sonraki eşleşme (Enter)", "Next match (Enter)"))
                        .clicked()
                        || arama_sonraki
                    {
                        self.arama_git(true);
                    }
                    if kapatma_boncugu(
                        ui,
                        "gecmis-arama-kapat",
                        dil.metin("Aramayı kapat (Esc)", "Close search (Esc)"),
                    )
                    .clicked()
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
                    self.ayar_durum_mesaji = Some(format!(
                        "{}: 127.0.0.1:{}",
                        self.ayar
                            .arayuz_dili
                            .metin("Komut köprüsü açık", "Command bridge enabled"),
                        k.port()
                    ));
                    self.kopru = Some(k);
                    self.kopru_son_tazeleme = None;
                }
                Err(e) => {
                    // Açılamıyorsa her karede yeniden denemeyelim.
                    self.ayar.kopru_etkin = false;
                    let mut mesaj = format!(
                        "{}: {e}",
                        self.ayar.arayuz_dili.metin(
                            "Komut köprüsü açılamadı",
                            "Could not start the command bridge"
                        )
                    );
                    // Kapatılan ayar kaydedilemezse bir sonraki açılışta yine denenir; söyle.
                    if let Err(kayit) = self.ayar.kaydet() {
                        mesaj.push_str(&format!(
                            " · {}: {kayit}",
                            self.ayar
                                .arayuz_dili
                                .metin("ayar kaydedilemedi", "settings not saved")
                        ));
                    }
                    self.ayar_durum_mesaji = Some(mesaj);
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
            kopru.kayit().yenile(taniticilari_topla(
                self.pencereli_sekmeler().map(|(_, s)| s),
            ));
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

    /// Ortak Kilim teması başka bir uygulamada değiştiyse bu kareden başlayarak uygulanır.
    fn kare_basi(&mut self, ctx: &Context) {
        self.tercih.ortaktan_tazele(ctx);
    }

    fn arka_plan(&mut self, ctx: &Context) {
        // Gizli konsolun yeri tepsinin varlığına bağlı: önce tepsi.
        self.tepsiyi_esitle(ctx);
        self.arka_plan_isleri(ctx);
    }

    fn ek_pencereler(&self) -> Vec<EkPencere> {
        self.ek_pencereler.iter().map(|p| p.tanim.clone()).collect()
    }

    fn pencereye_gec(&mut self, kimlik: Option<ViewportId>) -> bool {
        self.pencereye_gec_ic(kimlik)
    }

    fn ust_cubuk(&mut self, ui: &mut Ui, denetim: &mut PencereDenetimi) {
        kilim_pencere::baslik_dili_ingilizce(ui.ctx(), self.ayar.arayuz_dili == ArayuzDili::En);
        let palet = TasarimPaleti::baglamdan(ui.ctx());
        let ctx = ui.ctx().clone();
        let serit_alti = ui.max_rect().bottom();
        let suruklenen = self.suruklenen_sekme;
        let pencereler = self.tasima_hedefleri();
        if let Some(eylem) = sekme_cubugunu_ciz(
            ui,
            &self.sekmeler,
            &self.gizli_sekmeler,
            self.etkin_sekme,
            &self.profiller,
            self.ayar.sekme_kenarlik_rengi,
            &palet,
            denetim,
            &mut self.suruklenen_sekme,
            &self.ayar.kisayollar,
            self.ayar.morpheus_basliklar,
            &mut self.sekme_ortalari,
            &pencereler,
        ) {
            self.sekme_eylemini_uygula(&ctx, eylem);
        }
        self.suruklemeyi_isle(&ctx, suruklenen, serit_alti);
    }

    fn govde(&mut self, ui: &mut Ui, _denetim: &mut PencereDenetimi) {
        let ctx = ui.ctx().clone();
        self.arka_plan_isleri(&ctx);
        self.klavye_ve_pano_isle(&ctx);
        self.birakilan_dosyalari_isle(&ctx);

        let palet = TasarimPaleti::baglamdan(&ctx);
        let mut tuval_eylemi = None;
        let tekerlek_kapali = self.modal_acik_mi();

        if self.ayar.yazma_satiri {
            self.dikte_sonucunu_al(&ctx);
            self.yazma.oneri = self
                .etkin_bolme()
                .and_then(|b| soluk_oneri(&*b.term.lock()));
            if let Some(eylem) = self.yazma.ciz(ui, &palet, &self.ayar) {
                self.yazma_eylemini_uygula(&ctx, eylem);
            }
        } else {
            self.yazma.dikte.vazgec();
            self.yazma.odakta = false;
            self.yazma.yukseklik = 0.0;
            self.yazma.alan = None;
        }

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
                    tekerlek_kapali,
                    &mut tuval_eylemi,
                );
            });
        }

        if let Some(e) = tuval_eylemi {
            self.tuval_eylemini_uygula(&ctx, e);
        }

        // Yardımcı pencereler
        if let Some((id, _)) = &self.yapistirma_onayi
            && !self
                .etkin_bolme()
                .is_some_and(|bolme| bolme.id == *id && !bolme.cikti_mi())
        {
            self.yapistirma_onayi = None;
        }
        if let Some((_, analiz)) = self.yapistirma_onayi.clone()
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
            && let Some(secim) = buyruk_paleti_ciz(
                &ctx,
                &mut self.palet_sorgu,
                &self.profiller,
                &palet,
                &self.ayar.kisayollar,
            )
        {
            self.palet_acik = false;
            match secim {
                PaletSecimi::Eylem(e) => self.eylemi_calistir(&ctx, e),
                PaletSecimi::Kabuk(p) => {
                    let dizin = self.etkin_dizin();
                    self.yeni_sekme_ac(&ctx, p, dizin);
                }

                PaletSecimi::Kapat => {}
            }
        }

        if self.yer_imleri_acik
            && let Some(secim) = dizin_yer_imleri_ciz(
                &ctx,
                &mut self.yer_imleri_acik,
                &self.yer_imleri.dizinler,
                self.yer_imleri_mesaj.as_deref(),
            )
        {
            match secim {
                YerImiSecimi::DizinSec => {
                    if let Some(dizin) = rfd::FileDialog::new().pick_folder() {
                        self.yer_imini_guncelle(dizin, true);
                    }
                }
                YerImiSecimi::Kaldir(dizin) => self.yer_imini_guncelle(dizin, false),
                YerImiSecimi::Ac(dizin) => self.yer_iminde_sekme_ac(&ctx, dizin),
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
        self.bildirimi_ciz(&ctx, &palet);
        self.birakma_isaretini_ciz(&ctx, &palet);
    }

    fn kapatma_istegi(&mut self, ctx: &Context) -> KapatmaKarari {
        let tepsi = self.tepsi_var() && !self.cikis_istendi;
        if tepsi && self.ayar.kapatinca_tepsiye && !self.sekmeler.is_empty() {
            self.gizlenen.insert(ctx.viewport_id());
            return KapatmaKarari::TepsiyeGizle;
        }
        let ek = self.ek_pencere_ciziliyor();
        if ek || self.baska_pencerede_sekme_var() {
            // Öteki pencereler sürüyor: yalnız bu pencerenin sekmeleri kapanır.
            self.pencerenin_sekmelerini_kapat();
            ctx.request_repaint_of(ViewportId::ROOT);
            if ek {
                return KapatmaKarari::Kapat;
            }
            self.gizlenen.insert(ViewportId::ROOT);
            return KapatmaKarari::TepsiyeGizle;
        }
        if tepsi && !self.gizli_sekmeler.is_empty() {
            // Uygulamaların gizli konsolları pencereyle birlikte ölmesin; onlar bitince çıkılır.
            self.gorunen_sekmeleri_beklet();
            self.pencerenin_sekmelerini_kapat();
            self.gizlenen.insert(ViewportId::ROOT);
            return KapatmaKarari::TepsiyeGizle;
        }
        self.sekmeleri_son_kaydet();
        self.tum_sekmeleri_kapat();
        KapatmaKarari::Kapat
    }
}

/// `--dizin <yol>` argümanı geçerli bir dizinse onu döndürür.
pub fn komut_satiri_dizini() -> Option<PathBuf> {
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
