//! `alacritty_terminal` + Windows ConPTY oturumu, OSC 7 / 9;9 dizin izleme ve
//! tepkisel `egui` uyandırma döngüsü (`unwrap()` yok).

use crate::is_takibi::{BitenIs, IsTakibi, istemdeki_komut};
use crate::kabuk::{KabukProfili, KabukTuru};
use crate::osc::{OscTarayici, baslik_kisalt, basliktan_dizin_adayi};
use alacritty_terminal::event::{Event, EventListener, OnResize, WindowSize};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::search::{Match, RegexIter, RegexSearch};
use alacritty_terminal::term::{Config as TermConfig, Term};
use alacritty_terminal::tty::{self, ChildEvent, EventedPty, EventedReadWrite, Options, Shell};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use egui::Context;
use parking_lot::Mutex;
use polling::{Event as PollingEvent, Events, PollMode, Poller};
use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};
use std::io::{self, ErrorKind, Read, Write};
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use thiserror::Error;
use ucbirim_kopru::CiktiTamponu;

const OKUMA_TAMPONU: usize = 0x10_000; // 64 KiB
const EN_COK_KILITLI_OKUMA: usize = u16::MAX as usize;

#[derive(Debug, Error)]
pub enum UcbirimHatasi {
    #[error("ConPTY / PTY başlatılamadı: {0}")]
    PtyBaslatilamadi(#[from] io::Error),
}

/// İleti kanalından PTY arka plan döngüsüne giden buyruklar.
#[derive(Debug)]
enum PtyBuyrugu {
    Girdi(Cow<'static, [u8]>),
    Boyutla(WindowSize),
    Kapat,
}

type PtyGonderici = Arc<Mutex<Option<(Sender<PtyBuyrugu>, Arc<Poller>)>>>;

/// Buyruğu PTY döngüsüne iletir ve döngüyü uyandırır; iletildiyse `true`.
///
/// `false` yalnız döngü bittiğinde (kabuk çıktı ya da oturum kapandı) ya da poller
/// bozulduğunda olur. Kapanmış oturuma giden tuş/boyut buyruğunun gidecek yeri yoktur;
/// çağıranlar bu yüzden sonucu yok sayabilir (oturumun kapandığını `cikti_mi` söyler).
fn buyruk_ilet(tx: &Sender<PtyBuyrugu>, poller: &Poller, buyruk: PtyBuyrugu) -> bool {
    tx.send(buyruk).is_ok() && poller.notify().is_ok()
}

/// Köprü için tutulan son çıktının en çok bayt sayısı.
const KOPRU_CIKTI_BAYT: usize = ucbirim_kopru::Sinirlar::EN_COK_BAYT;

#[derive(Clone)]
pub struct UcbirimVekili {
    ctx: Context,
    uyanma_bekliyor: Arc<AtomicBool>,
    baslik: Arc<Mutex<Option<String>>>,
    dizin: Arc<Mutex<PathBuf>>,
    /// Başlıktan çıkan, henüz dosya sisteminde doğrulanmamış dizin adayı.
    baslik_dizin_adayi: Arc<Mutex<Option<PathBuf>>>,
    cikis_kod: Arc<Mutex<Option<Option<i32>>>>,
    kapatildi: Arc<AtomicBool>,
    tx: PtyGonderici,
    pano_yaz: Arc<Mutex<Option<String>>>,
    zil_ani: Arc<Mutex<Option<Instant>>>,
    isler: Arc<Mutex<IsTakibi>>,
    /// Ham PTY çıktısının sınırlı son kopyası (yerel köprü okur).
    cikti: Arc<Mutex<CiktiTamponu>>,
}

impl UcbirimVekili {
    fn yeni(ctx: Context, baslangic_dizini: PathBuf) -> Self {
        Self {
            ctx,
            uyanma_bekliyor: Arc::new(AtomicBool::new(false)),
            baslik: Arc::new(Mutex::new(None)),
            dizin: Arc::new(Mutex::new(baslangic_dizini)),
            baslik_dizin_adayi: Arc::new(Mutex::new(None)),
            cikis_kod: Arc::new(Mutex::new(None)),
            kapatildi: Arc::new(AtomicBool::new(false)),
            tx: Arc::new(Mutex::new(None)),
            pano_yaz: Arc::new(Mutex::new(None)),
            zil_ani: Arc::new(Mutex::new(None)),
            isler: Arc::default(),
            cikti: Arc::new(Mutex::new(CiktiTamponu::yeni(KOPRU_CIKTI_BAYT))),
        }
    }

    /// Bayrağı yalnız çizim indirir; çizilmeyen (gizli) sekmenin kapanışı ona takılmasın.
    fn kapandi(&self) {
        self.kapatildi.store(true, Ordering::Release);
        crate::uyandirma::uyandir(&self.ctx);
    }

    /// Uzun iş bitti: çizilmeyen (gizli) sekme de arayüzü uyandırsın. Durulma süresini arayüz
    /// bekler; buradan istenen gecikmeli çizimi egui, bekleyen hemen çizim varken atar.
    fn is_bitti(&self) {
        crate::uyandirma::uyandir(&self.ctx);
    }

    fn uyandir(&self) {
        if !self.uyanma_bekliyor.swap(true, Ordering::AcqRel) {
            crate::uyandirma::uyandir(&self.ctx);
        }
    }
}

impl EventListener for UcbirimVekili {
    fn send_event(&self, event: Event) {
        match event {
            Event::Wakeup => self.uyandir(),
            Event::Title(t) => {
                if self.isler.lock().baslik(&t, Instant::now()) {
                    self.is_bitti();
                }
                // Ayrıştırıcı bu olayı `Term` kilidi altında gönderir; `is_dir` burada değil,
                // `pty_oku` kilidi bıraktıktan sonra yapılır.
                if let Some(aday) = basliktan_dizin_adayi(&t) {
                    *self.baslik_dizin_adayi.lock() = Some(aday);
                }
                *self.baslik.lock() = Some(t);
                self.uyandir();
            }
            Event::ResetTitle => {
                *self.baslik.lock() = None;
                self.uyandir();
            }
            Event::ClipboardStore(_, metin) => {
                *self.pano_yaz.lock() = Some(metin);
                self.uyandir();
            }
            Event::PtyWrite(metin) => {
                if let Some((tx, poller)) = self.tx.lock().as_ref() {
                    buyruk_ilet(
                        tx,
                        poller,
                        PtyBuyrugu::Girdi(Cow::Owned(metin.into_bytes())),
                    );
                }
            }
            Event::Bell => {
                *self.zil_ani.lock() = Some(Instant::now());
                self.uyandir();
            }
            Event::ChildExit(durum) => {
                *self.cikis_kod.lock() = Some(durum.code());
                self.kapandi();
            }
            Event::Exit => {
                self.kapandi();
            }
            _ => {}
        }
    }
}

/// Boyut bilgisi için hafif `Dimensions` uygulaması.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IzgaraBoyutu {
    pub sutun: usize,
    pub satir: usize,
}

impl Dimensions for IzgaraBoyutu {
    fn total_lines(&self) -> usize {
        self.satir
    }

    fn screen_lines(&self) -> usize {
        self.satir
    }

    fn columns(&self) -> usize {
        self.sutun
    }
}

/// Bir oturuma arayüz iş parçacığı dışından yazmak için klonlanabilir tutamaç.
///
/// `BolmeOturumu` arayüzde yaşar; köprü ise kendi iş parçacığında çalışır. Bu tutamaç
/// yalnız PTY yazma kanalını ve poller'ı taşır, bu yüzden `Send + Sync`dir.
#[derive(Clone)]
pub struct OturumYazici {
    tx: Sender<PtyBuyrugu>,
    poller: Arc<Poller>,
}

impl OturumYazici {
    /// PTY'ye ham bayt yazar ve poller'ı uyandırır.
    pub fn yaz(&self, baytlar: impl Into<Cow<'static, [u8]>>) {
        let b = baytlar.into();
        if b.is_empty() {
            return;
        }
        buyruk_ilet(&self.tx, &self.poller, PtyBuyrugu::Girdi(b));
    }
}

/// Yeni açılan kabuğun konsola bağlanması için kapanışta en az ve en çok bu kadar beklenir.
/// Alt sınır, kabuğu ayrıca başlatan sarmalayıcılar (`pwsh-bun`) içindir.
const BAGLANMA_SURESI: std::ops::Range<Duration> =
    Duration::from_millis(600)..Duration::from_millis(1500);

/// Tek bir uçbirim bölmesinin ConPTY + `alacritty_terminal` oturumu.
pub struct BolmeOturumu {
    acilis: Instant,
    kabuk_pid: Option<u32>,
    pub id: u64,
    pub profil: KabukProfili,
    pub term: Arc<FairMutex<Term<UcbirimVekili>>>,
    vekil: UcbirimVekili,
    tx: Sender<PtyBuyrugu>,
    poller: Arc<Poller>,
    is_parcacigi: Option<JoinHandle<()>>,
    son_pencere_boyutu: WindowSize,
}

impl BolmeOturumu {
    /// Verilen kabuk profili ve başlangıç diziniyle yeni bir ConPTY oturumu başlatır.
    ///
    /// # Hatalar
    /// ConPTY veya poller oluşturulamazsa `UcbirimHatasi` döndürür.
    pub fn yeni(
        id: u64,
        profil: KabukProfili,
        baslangic_dizini: PathBuf,
        boyut: WindowSize,
        gecmis_satiri: usize,
        ctx: Context,
    ) -> Result<Self, UcbirimHatasi> {
        let mut env = HashMap::new();
        env.insert("TERM".into(), "xterm-256color".into());
        env.insert("COLORTERM".into(), "truecolor".into());

        let secenekler = Options {
            shell: Some(Shell::new(
                profil.program.clone(),
                profil.argumanlar.clone(),
            )),
            working_directory: Some(baslangic_dizini.clone()),
            drain_on_exit: true,
            env,
            #[cfg(target_os = "windows")]
            escape_args: false,
        };

        let pty = tty::new(&secenekler, boyut, id)?;
        #[cfg(windows)]
        let kabuk_pid = pty.child_watcher().pid().map(std::num::NonZeroU32::get);
        #[cfg(not(windows))]
        let kabuk_pid = Some(pty.child().id());
        let mut oturum =
            Self::hazir_pty(id, profil, baslangic_dizini, boyut, gecmis_satiri, ctx, pty)?;
        oturum.kabuk_pid = kabuk_pid;
        Ok(oturum)
    }

    /// Hazır bir PTY ile oturum kurar (ör. Windows varsayılan uçbirim devrinden gelen konsol).
    ///
    /// # Hatalar
    /// Poller ya da PTY iş parçacığı oluşturulamazsa `UcbirimHatasi` döndürür.
    pub fn hazir_pty<P>(
        id: u64,
        profil: KabukProfili,
        baslangic_dizini: PathBuf,
        boyut: WindowSize,
        gecmis_satiri: usize,
        ctx: Context,
        mut pty: P,
    ) -> Result<Self, UcbirimHatasi>
    where
        P: EventedPty + OnResize + Send + 'static,
    {
        let vekil = UcbirimVekili::yeni(ctx.clone(), baslangic_dizini.clone());
        let izgaraboyut = IzgaraBoyutu {
            sutun: usize::from(boyut.num_cols).max(2),
            satir: usize::from(boyut.num_lines).max(1),
        };
        let term_ayar = TermConfig {
            scrolling_history: gecmis_satiri,
            ..Default::default()
        };
        let term = Arc::new(FairMutex::new(Term::new(
            term_ayar,
            &izgaraboyut,
            vekil.clone(),
        )));

        pty.on_resize(boyut);
        let poller = Arc::new(Poller::new()?);
        let (tx, rx) = mpsc::channel();
        *vekil.tx.lock() = Some((tx.clone(), poller.clone()));

        let term_kopya = term.clone();
        let poller_kopya = poller.clone();
        let vekil_kopya = vekil.clone();
        let is_parcacigi = std::thread::Builder::new()
            .name(format!("kilim-pty-{id}"))
            .spawn(move || {
                pty_dongusu(pty, poller_kopya, rx, term_kopya, vekil_kopya);
            })?;

        Ok(Self {
            acilis: Instant::now(),
            kabuk_pid: None,
            id,
            profil,
            term,
            vekil,
            tx,
            poller,
            is_parcacigi: Some(is_parcacigi),
            son_pencere_boyutu: boyut,
        })
    }

    /// Bu oturumun başlattığı kabuğun süreç numarası; hazır PTY'de `None`.
    pub fn kabuk_pid(&self) -> Option<u32> {
        self.kabuk_pid
    }

    pub fn kabuk_turu(&self) -> KabukTuru {
        self.profil.tur
    }

    pub fn uyanma_temizle(&self) {
        self.vekil.uyanma_bekliyor.store(false, Ordering::Release);
    }

    pub fn baslik(&self) -> String {
        if let Some(t) = self.vekil.baslik.lock().as_ref() {
            let temiz = t.trim();
            if !temiz.is_empty() {
                return baslik_kisalt(temiz);
            }
        }
        self.profil.ad.clone()
    }

    pub fn calisma_dizini(&self) -> PathBuf {
        self.vekil.dizin.lock().clone()
    }

    pub fn cikti_mi(&self) -> bool {
        self.vekil.kapatildi.load(Ordering::Acquire)
    }

    pub fn bekleyen_pano_yazisi(&self) -> Option<String> {
        self.vekil.pano_yaz.lock().take()
    }

    pub fn zil_aktif_mi(&self) -> bool {
        let mut kilit = self.vekil.zil_ani.lock();
        if let Some(t) = *kilit {
            if t.elapsed().as_millis() < 140 {
                return true;
            }
            *kilit = None;
        }
        false
    }

    /// Kullanıcı Enter'a basıyor: istemde yazılı komut varsa süresi izlenir. Enter'dan önce çağrılır.
    pub fn komut_izle(&self) {
        if let Some(komut) = istemdeki_komut(&*self.term.lock()).filter(|k| !k.is_empty()) {
            self.vekil
                .isler
                .lock()
                .komut_basladi(&komut, Instant::now());
        }
    }

    /// Biten uzun işin haberi olgunlaşana dek kalan süre; beklenen haber yoksa `None`.
    pub fn is_haberine_kalan(&self) -> Option<Duration> {
        self.vekil.isler.lock().kalan_durulma(Instant::now())
    }

    /// Biten ve haber verilmeyi bekleyen uzun iş; bir kez döner.
    pub fn biten_isi_al(&self) -> Option<BitenIs> {
        self.vekil.isler.lock().al(Instant::now())
    }

    /// PTY'ye ham UTF-8 veya VT kaçış baytları gönderir.
    pub fn yazi_gonder(&self, baytlar: impl Into<Cow<'static, [u8]>>) {
        let b = baytlar.into();
        if b.is_empty() {
            return;
        }
        buyruk_ilet(&self.tx, &self.poller, PtyBuyrugu::Girdi(b));
    }

    /// Arayüz dışından (köprü iş parçacığı) yazmak için klonlanabilir tutamaç.
    pub fn yazici(&self) -> OturumYazici {
        OturumYazici {
            tx: self.tx.clone(),
            poller: self.poller.clone(),
        }
    }

    /// Ham çıktının sınırlı son kopyası (yerel köprü okur).
    pub fn cikti_tamponu(&self) -> Arc<Mutex<CiktiTamponu>> {
        self.vekil.cikti.clone()
    }

    /// Hem Alacritty `Term`'i hem ConPTY penceresini aynı boyuta getirir.
    pub fn yeniden_boyutla(&mut self, boyut: WindowSize) {
        if boyut.num_cols == self.son_pencere_boyutu.num_cols
            && boyut.num_lines == self.son_pencere_boyutu.num_lines
            && boyut.cell_width == self.son_pencere_boyutu.cell_width
            && boyut.cell_height == self.son_pencere_boyutu.cell_height
        {
            return;
        }
        self.son_pencere_boyutu = boyut;
        let izgaraboyut = IzgaraBoyutu {
            sutun: usize::from(boyut.num_cols).max(2),
            satir: usize::from(boyut.num_lines).max(1),
        };
        self.term.lock().resize(izgaraboyut);
        buyruk_ilet(&self.tx, &self.poller, PtyBuyrugu::Boyutla(boyut));
    }

    pub fn kaydir(&self, kaydirma: Scroll) {
        self.term.lock().scroll_display(kaydirma);
        self.vekil.uyandir();
    }

    pub fn ekrani_temizle(&self) {
        // Görünür ekranı + kaydırma geçmişini sıfırla (Ctrl+L benzeri temiz durum).
        self.term.lock().scroll_display(Scroll::Bottom);
        // Kabuğa Ctrl+L göndererek istem satırını temiz yeniden çizdir.
        self.yazi_gonder(&b"\x0c"[..]);
    }

    pub fn tumunu_sec(&self) {
        let mut t = self.term.lock();
        let en_ust = t.topmost_line();
        let en_alt = t.bottommost_line();
        let son_sutun = Column(t.columns().saturating_sub(1));
        let mut secim = Selection::new(
            SelectionType::Simple,
            Point::new(en_ust, Column(0)),
            Side::Left,
        );
        secim.update(Point::new(en_alt, son_sutun), Side::Right);
        t.selection = Some(secim);
    }

    pub fn secili_metin(&self) -> Option<String> {
        self.term.lock().selection_to_string()
    }

    pub fn secimi_temizle(&self) {
        self.term.lock().selection = None;
    }

    pub fn secimi_baslat(&self, tur: SelectionType, nokta: Point, taraf: Side) {
        let mut t = self.term.lock();
        t.selection = Some(Selection::new(tur, nokta, taraf));
    }

    pub fn secimi_guncelle(&self, nokta: Point, taraf: Side) {
        let mut t = self.term.lock();
        if let Some(sec) = t.selection.as_mut() {
            sec.update(nokta, taraf);
        }
    }

    /// Geçmişte regex/düz metin arar ve eşleşmeleri döndürür.
    pub fn ara(&self, sorgu: &str) -> Vec<Match> {
        if sorgu.is_empty() {
            return Vec::new();
        }
        let Ok(mut arama) = RegexSearch::new(sorgu) else {
            return Vec::new();
        };
        let t = self.term.lock();
        let bas = Point::new(t.topmost_line(), Column(0));
        let son = Point::new(t.bottommost_line(), Column(t.columns().saturating_sub(1)));
        RegexIter::new(
            bas,
            son,
            alacritty_terminal::index::Direction::Right,
            &t,
            &mut arama,
        )
        .take(500)
        .collect()
    }

    pub fn gorunume_odaklan(&self, nokta: Point) {
        let mut t = self.term.lock();
        t.scroll_to_point(nokta);
    }

    pub fn kapat(&mut self) {
        // Kabuk konsola bağlanmadan kapatılan sözde konsolun kapanış sinyali kimseye ulaşmaz;
        // kabuk sonradan bağlanıp sahipsiz yaşar. Bağlandığını ilk pencere başlığı gösterir.
        while self.is_parcacigi.is_some()
            && self.vekil.cikis_kod.lock().is_none()
            && (self.acilis.elapsed() < BAGLANMA_SURESI.start
                || self.vekil.baslik.lock().is_none()
                    && self.acilis.elapsed() < BAGLANMA_SURESI.end)
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        buyruk_ilet(&self.tx, &self.poller, PtyBuyrugu::Kapat);
        if let Some(h) = self.is_parcacigi.take() {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "PTY döngüsü panikle bitse de oturum kapanıyor; bildirilecek yer yok"
            )]
            let _ = h.join();
        }
    }
}

impl Drop for BolmeOturumu {
    fn drop(&mut self) {
        // Beklenmezse süreç, sözde konsol kapanmadan çıkabilir ve kabuk sahipsiz kalır.
        self.kapat();
    }
}

fn pty_dongusu<P: EventedPty + OnResize>(
    mut pty: P,
    poller: Arc<Poller>,
    rx: Receiver<PtyBuyrugu>,
    term: Arc<FairMutex<Term<UcbirimVekili>>>,
    vekil: UcbirimVekili,
) {
    let mut parser: Processor<StdSyncHandler> = Processor::new();
    let mut osc = OscTarayici::default();
    let mut tampon = [0u8; OKUMA_TAMPONU];
    let mut yazma_kuyrugu: VecDeque<(Cow<'static, [u8]>, usize)> = VecDeque::new();

    let mut ilgi = PollingEvent::readable(0);
    // SAFETY: `pty` bu işlev bitene dek yaşar ve çıkışta `deregister` ile çıkarılır.
    if unsafe { pty.register(&poller, ilgi, PollMode::Level) }.is_err() {
        return;
    }

    let mut olaylar = match NonZeroUsize::new(256) {
        Some(cap) => Events::with_capacity(cap),
        None => return,
    };

    'ana: loop {
        let zaman_asimi = parser
            .sync_timeout()
            .sync_timeout()
            .map(|st| st.saturating_duration_since(Instant::now()));

        olaylar.clear();
        if let Err(e) = poller.wait(&mut olaylar, zaman_asimi) {
            if e.kind() == ErrorKind::Interrupted {
                continue;
            }
            break 'ana;
        }

        // Yalnız eşzamanlı güncelleme (DEC 2026) süresi GERÇEKTEN dolduysa kes. `notify()` ile
        // gelen girdi uyanışı da boş olay döndürür; onu zaman aşımı sanmak Claude Code gibi
        // uygulamaların çerçevelerini her tuşta yarıda kesiyor, yarım çerçeve + fazla çizim.
        if olaylar.is_empty()
            && parser
                .sync_timeout()
                .sync_timeout()
                .is_some_and(|st| Instant::now() >= st)
        {
            parser.stop_sync(&mut *term.lock());
            vekil.send_event(Event::Wakeup);
        }

        while let Ok(buyruk) = rx.try_recv() {
            match buyruk {
                PtyBuyrugu::Girdi(b) => yazma_kuyrugu.push_back((b, 0)),
                PtyBuyrugu::Boyutla(boyut) => pty.on_resize(boyut),
                PtyBuyrugu::Kapat => break 'ana,
            }
        }

        for olay in olaylar.iter() {
            match olay.key {
                tty::PTY_CHILD_EVENT_TOKEN => {
                    if let Some(ChildEvent::Exited(durum)) = pty.next_child_event() {
                        if let Some(s) = durum {
                            vekil.send_event(Event::ChildExit(s));
                        }
                        // Çıkış anında borudaki son çıktıyı boşalt; okuma hatası artık önemsiz,
                        // çünkü döngü her durumda burada biter.
                        #[expect(
                            clippy::let_underscore_must_use,
                            reason = "kabuk çıktı; son okumanın hatası kapanışı değiştirmez"
                        )]
                        let _ =
                            pty_oku(&mut pty, &mut parser, &mut osc, &term, &vekil, &mut tampon);
                        term.lock().exit();
                        vekil.send_event(Event::Exit);
                        break 'ana;
                    }
                }
                tty::PTY_READ_WRITE_TOKEN => {
                    if olay.is_interrupt() {
                        continue;
                    }
                    if olay.readable
                        && pty_oku(&mut pty, &mut parser, &mut osc, &term, &vekil, &mut tampon)
                            .is_err()
                    {
                        break 'ana;
                    }
                    if olay.writable && pty_yaz(&mut pty, &mut yazma_kuyrugu).is_err() {
                        break 'ana;
                    }
                }
                _ => {}
            }
        }

        // Kanalda bekleyen yazıları hemen göndermeyi dene; bitmezse writable ilgisi aç.
        if !yazma_kuyrugu.is_empty() && pty_yaz(&mut pty, &mut yazma_kuyrugu).is_err() {
            break 'ana;
        }

        let yazma_gerek = !yazma_kuyrugu.is_empty();
        if yazma_gerek != ilgi.writable {
            ilgi.writable = yazma_gerek;
            if pty.reregister(&poller, ilgi, PollMode::Level).is_err() {
                break 'ana;
            }
        }
    }

    #[expect(
        clippy::let_underscore_must_use,
        reason = "döngü bitiyor; poller da PTY de hemen düşürülecek"
    )]
    let _ = pty.deregister(&poller);
}

fn pty_oku<P: EventedReadWrite>(
    pty: &mut P,
    parser: &mut Processor<StdSyncHandler>,
    osc: &mut OscTarayici,
    term: &Arc<FairMutex<Term<UcbirimVekili>>>,
    vekil: &UcbirimVekili,
    tampon: &mut [u8],
) -> io::Result<()> {
    let mut islenmemis = 0usize;
    let mut islenen = 0usize;
    let kiralama = term.lease();
    let mut kilit = None;
    let mut dizin_adaylari: Vec<PathBuf> = Vec::new();

    loop {
        match pty.reader().read(&mut tampon[islenmemis..]) {
            Ok(0) if islenmemis == 0 => break,
            Ok(n) => islenmemis += n,
            Err(e) if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) => {
                if islenmemis == 0 {
                    break;
                }
            }
            Err(e) => return Err(e),
        }

        let t = match &mut kilit {
            Some(t) => t,
            None => kilit.insert(match term.try_lock_unfair() {
                None if islenmemis >= OKUMA_TAMPONU => term.lock_unfair(),
                None => continue,
                Some(t) => t,
            }),
        };

        let gelen = &tampon[..islenmemis];
        // Köprü için ham çıktının son kopyasını tut (`Term` kilidi altında, kısa).
        vekil.cikti.lock().ekle(gelen);
        dizin_adaylari.extend(osc.besle(gelen));

        parser.advance(&mut **t, gelen);
        islenen += islenmemis;
        islenmemis = 0;

        if islenen >= EN_COK_KILITLI_OKUMA {
            break;
        }
    }

    let is_bitti = kilit.as_ref().is_some_and(|t| {
        let mut isler = vekil.isler.lock();
        isler.komut_suruyor() && isler.cikti_geldi(istemdeki_komut(&**t).as_deref(), Instant::now())
    });

    // Dosya sistemi yoklaması (`is_dir`) kilit ve kiralama bırakıldıktan sonra: yavaş ya da
    // bağlı olmayan bir sürücüdeki yol arayüzün çizimini bekletmesin.
    drop(kilit);
    drop(kiralama);
    if is_bitti {
        vekil.is_bitti();
    }
    let baslik_adayi = vekil.baslik_dizin_adayi.lock().take();
    if let Some(dizin) = dizin_adaylari
        .into_iter()
        .rev()
        .chain(baslik_adayi)
        .find(|p| p.is_dir())
    {
        *vekil.dizin.lock() = dizin;
    }

    if parser.sync_bytes_count() < islenen && islenen > 0 {
        vekil.send_event(Event::Wakeup);
    }
    Ok(())
}

fn pty_yaz<P: EventedReadWrite>(
    pty: &mut P,
    kuyruk: &mut VecDeque<(Cow<'static, [u8]>, usize)>,
) -> io::Result<()> {
    while let Some((veri, imlec)) = kuyruk.front_mut() {
        let dilim = &veri[*imlec..];
        if dilim.is_empty() {
            kuyruk.pop_front();
            continue;
        }
        match pty.writer().write(dilim) {
            Ok(0) => break,
            Ok(n) => {
                *imlec += n;
                if *imlec >= veri.len() {
                    kuyruk.pop_front();
                }
            }
            Err(e) if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) => break,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Hücre/piksel boyutunu `alacritty_terminal::event::WindowSize`'a dönüştürür.
pub fn pencere_boyutu(sutun: usize, satir: usize, hucre_w: f32, hucre_h: f32) -> WindowSize {
    WindowSize {
        num_cols: (sutun.clamp(2, u16::MAX as usize)) as u16,
        num_lines: (satir.clamp(1, u16::MAX as usize)) as u16,
        cell_width: (hucre_w.round().clamp(1.0, u16::MAX as f32)) as u16,
        cell_height: (hucre_h.round().clamp(1.0, u16::MAX as f32)) as u16,
    }
}

/// İşaretçinin noktasını görünürlük kaydırmasını hesaba katarak `Term` noktasına çevirir.
pub fn gorunum_noktasi(display_offset: usize, satir: usize, sutun: usize) -> Point {
    let line = Line(satir as i32) - display_offset;
    Point::new(line, Column(sutun))
}

/// Seçim sınırını taşma olmadan güvenli kırpar.
pub fn nokta_sinirla(
    satir: usize,
    sutun: usize,
    max_satir: usize,
    max_sutun: usize,
) -> (usize, usize) {
    (
        satir.min(max_satir.saturating_sub(1)),
        sutun.min(max_sutun.saturating_sub(1)),
    )
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn kabuk_komutunun_suresi_istem_donunce_olculur() {
        for (id, bekleme) in [
            ("powershell", "Start-Sleep 2"),
            ("cmd", "ping -n 3 127.0.0.1"),
        ] {
            let kabuk = crate::kabuk::kurulu_kabuklari_algila(&[], Some(id))
                .into_iter()
                .find(|p| p.id == id)
                .unwrap();
            let boyut = pencere_boyutu(100, 24, 8.0, 16.0);
            let dizin = std::env::temp_dir();
            let oturum =
                BolmeOturumu::yeni(1, kabuk, dizin, boyut, 1000, Context::default()).unwrap();
            let bekle = |kosul: &dyn Fn() -> bool| {
                let bas = Instant::now();
                while !kosul() && bas.elapsed() < Duration::from_secs(20) {
                    std::thread::sleep(Duration::from_millis(20));
                }
                assert!(kosul(), "{id}");
            };
            let istemde =
                |komut: &str| istemdeki_komut(&*oturum.term.lock()).as_deref() == Some(komut);
            bekle(&|| istemde(""));
            oturum.yazi_gonder(bekleme.as_bytes().to_vec());
            bekle(&|| istemde(bekleme));
            oturum.komut_izle();
            oturum.yazi_gonder(&b"\r"[..]);
            bekle(&|| oturum.vekil.isler.lock().son_biten().is_some());
            let isler = oturum.vekil.isler.lock();
            let is = isler.son_biten().unwrap();
            assert!(is.sure > Duration::from_millis(1500), "{id} {is:?}");
        }
    }

    #[test]
    fn conpty_oturumu_baslar_ve_komut_yazar() {
        let profiller = crate::kabuk::kurulu_kabuklari_algila(&[], Some("cmd"));
        let cmd = profiller
            .into_iter()
            .find(|p| p.id == "cmd")
            .expect("Windows üzerinde cmd bulunmalı");
        let dizin = std::env::temp_dir();
        let boyut = pencere_boyutu(80, 24, 8.0, 16.0);
        let mut oturum =
            BolmeOturumu::yeni(1, cmd, dizin, boyut, 1000, Context::default()).unwrap();
        oturum.yazi_gonder(&b"echo KILIM_TEST\r\nexit\r\n"[..]);

        let bas = Instant::now();
        while !oturum.cikti_mi() && bas.elapsed().as_secs() < 5 {
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert!(oturum.cikti_mi(), "cmd oturumu çıkış komutuyla kapanmalı");
        oturum.kapat();
    }
}
