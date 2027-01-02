# Kilim Uçbirim — Başvuru ve İşletim El Kitabı (CHM Kılavuzu)

<p align="center">
  <a href="README.md">🇹🇷 Türkçe</a>
</p>

<p align="center">
  <a href="#ne-işe-yarar"><strong>📖 Belgeler</strong></a> • <a href="LICENSE"><strong>⚖️ Lisans</strong></a>
</p>

<p align="center">
  <a href="https://github.com/Ercaner1988/kilim-ucbirim/actions/workflows/ci.yml?query=branch%3Akilim-ucbirim"><img src="https://github.com/Ercaner1988/kilim-ucbirim/actions/workflows/ci.yml/badge.svg?branch=kilim-ucbirim" alt="Kilim Uçbirim CI"></a>
</p>

---

## 📑 İçindekiler ve Sekmeli Dizin (Index & Navigation)

<details open>
<summary><strong>[Ağaç Dizinini Daralt / Genişlet]</strong></summary>

- [Ne işe yarar](#ne-işe-yarar)
- [Örnek kullanım](#örnek-kullanım)
  - [Varsayılan kısayollar](#varsayılan-kısayollar)
  - [Ayarlar ve yerel yazı tipleri](#ayarlar-ve-yerel-yazı-tipleri)
  - [Komut köprüsü (`kilim-kopru`)](#komut-köprüsü-kilim-kopru)
  - [Windows varsayılan uçbirimi (deneysel)](#windows-varsayılan-uçbirimi-deneysel)
- [Kurulum](#kurulum)
- [Bağımlılıklar](#bağımlılıklar)
- [Mimari](#mimari)
- [Yenilikler](#yenilikler)

</details>

---

## Ne işe yarar

**Kilim Uçbirim**, Windows için sekmeli ve bölünebilir bir uçbirim öykünücüsüdür. Alacritty’nin `alacritty_terminal` çekirdeğini Windows ConPTY ile kullanır; arayüzü ve çizimi egui, wgpu ve Kilim temasıyla sağlanır. Çataldaki `master` Alacritty geçmişidir, Kilim kodu ayrı geçmişte geliştirilir.

- **Dizin yer imleri:** Alt çubuktaki `★` ile geçerli dizini kaydedin; **Yer İmleri** menüsünden seçerek o dizinde yeni kabuk açın.
- **Sekmeler, bölmeler ve Buyruk Paleti:** Kabuk profilleri, sürükle-sırala, geçmişte arama ve fare ipuçlarında görünen etkin kısayollar.
- **Sekmeyi başka pencereye taşıma:** Sekmeyi şeritte sürükleyerek sıralayın; şeridin altına ya da pencerenin dışına bırakınca ayrı pencere olur, başka bir Kilim penceresinin üstüne bırakınca oraya geçer. İçinde çalışan iş durmaz, ekran geçmişi korunur. Aynısı sağ tık menüsünden ve `Ctrl+Shift+E` ile yapılır. Pencereler sonraki açılışta sekmeleriyle geri gelir, yerleri hatırlanmaz. `--yeni-pencere` ile açılan pencere ayrı bir programdır; onunla sekme alışverişi yapılamaz.
- **Windows kabukları:** Windows PowerShell, CMD, PowerShell 7 (`pwsh`), Git Bash, kurulu her WSL dağıtımı ve Visual Studio Developer Command Prompt / PowerShell kendiliğinden algılanır; `ucbirim.toml` içindeki `[[ozel_kabuklar]]` ile kendi profillerinizi ekleyebilirsiniz. Alacritty’nin `terminal.shell` tercihi de bir profil olarak okunur ve Ayarlarda kabuk seçilmediyse varsayılan olur.
- **Dizin izleme:** Kabuk OSC 7 ya da OSC 9;9 ile çalışma dizinini bildirdiğinde alt çubuk, yer imleri ve “bu dizinde yeni sekme” onu kullanır. Sürükle-bırakılan yollar kabuk türüne göre tırnaklanır. Yazma satırı odaktaysa ya da dosya üstüne bırakılırsa yol oraya, değilse uçbirime gider; yönetici penceresi de Gezgin'den bırakılanı alır.
- **Kilim görünümü:** Açık/koyu tema, boncuk düğmeleri, ayarlanabilir renk ve saydamlık, kesirli DPI’da hücre hizası.
- **Yazma satırı (isteğe bağlı):** Pencerenin altında çok satırlı bir metin alanı. `Enter` yeni satır açar, `Ctrl+Enter` metni CLI’nın girdi satırına, imlecin olduğu yere işleyip gönderir; `Ctrl+Shift+Enter` göndermeden ekler. Claude Code’un soluk yazıyla gösterdiği yanıt önerisi satır boşken ipucu olur, `Tab` ile alınır. Öneri ekrandan okunur; CLI’nın görünümü değişirse çalışmayabilir.
- **Pano:** Seçilen metin seçim bitince panoya alınır. Panoda görsel varsa yapıştırınca `%LOCALAPPDATA%\kilim-ucbirim\yapistirilan` altına PNG yazılır ve yolu yapıştırılır; 30 günden eski görseller silinir. Gezgin'de kopyalanan dosyalar (görsel, video vb.) kopyalanmadan kendi yollarıyla yapıştırılır.
- **Tepsi ve gizli sekmeler:** Tesbih boncuğu simgesinden pencere geri çağrılır. Başka programların açtığı konsollar öne geçebilir, arka planda ya da gizli açılabilir.
- **Tek pencere:** Kilim açıkken yapılan her yeni açılış ayrı pencere yerine o pencerede sekme olur. Pencere yönetici yetkiliyse sekme de öyledir; başka programların açtığı konsollar ise kendi yetkileriyle kalır. Dışarıdan yalnız “bu klasörde sekme aç” ve “bu hazır konsolu devral” istekleri kabul edilir, komut kabul edilmez. Buna karşın aynı kullanıcının yetkisiz bir programı, yönetici penceresinde boş bir kabuk açtırabilir; istemiyorsanız `tek_pencere` ayarını kapatın. Tek seferlik ayrı pencere: `kilim-ucbirim --yeni-pencere`. Yetkisiz bir pencere açıkken yönetici olarak başlatılan Kilim kendi penceresini açar.
- **İş bitti bildirimi:** 30 saniyeden uzun süren bir komut bitince ya da Claude Code sırayı size bırakınca, o sekmeye bakmıyorsanız Windows bildirimi gelir; tıklayınca sekmesi açılır. Komutlar PowerShell, CMD ve Bash'in öntanımlı istemlerinde tanınır; özelleştirilmiş istemlerde yalnız başlığında ilerleme simgesi gösteren programlar izlenir.
- **Sekmeleri geri açma:** Kilim kapanırken açık olan sekmeler, bölmeler ve klasörleri sonraki açılışta geri gelir. İçinde Claude Code çalışan sekme, ona ilk geçişinizde aynı oturumu `claude --resume` ile sürdürür; böylece oturumların hepsi birden belleğe yüklenmez. Ekrandaki eski çıktı ve Claude'u başlatırken verdiğiniz ek seçenekler geri gelmez. Kayıt `%APPDATA%\kilim-ucbirim\sekmeler.toml` dosyasındadır; `sekmeleri_geri_ac` ayarı kapatılınca boşaltılır. `--yeni-pencere` ile açılan pencere sekmeleri ne geri açar ne kaydeder.
- **Yerel komut köprüsü:** `kilim-kopru.exe` ayrı istemcidir. Ayarlarda açıkça etkinleştirilmedikçe köprü kapalıdır; yalnız geri döngüye bağlanır ve bağlantıda jeton ister. Jetonu paylaşmayın. Jeton bir yetki sınırı değil, kaza önleyicidir: aynı Windows kullanıcısıyla çalışan her program jeton dosyasını okuyabilir. Köprünün erişimi, açık uçbirim oturumlarında komut çalıştırmayı kapsar; yalnız güvendiğiniz yerel istemciler için açın. Ayrıntı: [Komut köprüsü](#komut-köprüsü-kilim-kopru).

## Örnek kullanım

1. `kilim-ucbirim.exe` dosyasını çalıştırın veya bir dizinde `kilim-ucbirim.exe --dizin .` kullanın.
2. `Ctrl+Shift+T` ile sekme, `Ctrl+Shift+P` ile Buyruk Paleti açın.
3. Alt çubuktan bir dizin kaydedin; `Ctrl+Shift+J` ile yer imlerini açın.

### Varsayılan kısayollar

| Eylem | Kısayol |
|---|---|
| Sonraki / önceki sekme | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Doğrudan sekmeye geçiş | `Ctrl+1` .. `Ctrl+9` |
| Yeni sekme | `Ctrl+Shift+T` |
| Sekmeyi / bölmeyi kapat | `Ctrl+Shift+W` |
| Kayıtlı kabuğu yeni sekmede aç | `Ctrl+Shift+1` .. `Ctrl+Shift+9` |
| Kopyala / yapıştır | `Ctrl+Shift+C` / `Ctrl+Shift+V` (ayrıca `Shift+Insert`) |
| Buyruk Paleti (aç / kapat) | `Ctrl+Shift+P` |
| Ayarlar (aç / kapat) / Ayarları Kaydet (Ayarlar açıkken) | `Ctrl+,` / `Ctrl+S` |
| Kabuk ve yönetim dizelgesi / Hakkında | `Ctrl+Shift+M` / `Ctrl+Shift+H` |
| Geçmişte ileri / geri arama | `Ctrl+Shift+F` / `Ctrl+Shift+B` |
| Sonraki / önceki arama sonucu (arama açıkken) | `Enter` / `Shift+Enter` |
| Sonraki / önceki bölmeye odaklan | `Ctrl+Shift+N` / `Ctrl+Shift+I` |
| Etkin sekmeyi yeniden adlandır / çoğalt / kapat | `Ctrl+Shift+F2` / `Ctrl+Shift+F3` / `Ctrl+Shift+F4` |
| Sağdaki / diğer sekmeleri kapat | `Ctrl+Shift+F5` / `Ctrl+Shift+F6` |
| Etkin sekmeyi sola / sağa taşı | `Ctrl+Shift+F7` / `Ctrl+Shift+F8` |
| Etkin sekmeyi yeni pencereye taşı | `Ctrl+Shift+E` |
| Çalışma dizinini değiştir / Gezginde aç / panoya al / üst dizine geç | `Ctrl+Shift+F9` / `Ctrl+Shift+F10` / `Ctrl+Shift+F11` / `Ctrl+Shift+F12` |
| Tümünü seç / ekranı temizle | `Ctrl+Shift+A` / `Ctrl+Shift+L` |
| Dizin yer imlerini göster / geçerli dizini kaydet | `Ctrl+Shift+J` / `Ctrl+Shift+K` |
| Yazma satırını aç / odağı satır ile uçbirim arasında değiştir | `Ctrl+Shift+Y` |
| Yazma satırına sesle yaz: başlat / bitir (`Esc` vazgeçer) | `Ctrl+Shift+Space` |
| Yazma satırı: gönder / göndermeden ekle / uçbirime dön | `Ctrl+Enter` / `Ctrl+Shift+Enter` / `Esc` |
| Gizli sekmeleri göster | `Ctrl+Shift+G` |
| Yapıştırma onayı: olduğu gibi / tek satır / iptal | `Ctrl+Enter` / `Alt+T` / `Esc` |
| Dizin seçerek yeni sekme | `Ctrl+Shift+O` |
| Yatay / dikey / akıllı bölme | `Alt+Shift+-` / `Alt+Shift++` / `Alt+Shift+D` |
| Yazı boyutu: büyüt / küçült / sıfırla | `Ctrl++` (ya da `Ctrl+=`) / `Ctrl+-` / `Ctrl+0` |
| Açık pencereyi kapat (yer imleri, arama vb.) | `Esc` |

Rakamlı ve işaretli kısayollar tuşun kendisine bakar: Türkçe Q'da `Ctrl+Shift+2`, Shift+2'nin
yazdığı `'` işaretine takılmaz. Aynı düzende `+` Shift+4'te olduğundan `Ctrl+Shift+4` dördüncü
kabuğu açar; yazı sayısal takımdaki `Ctrl++` ile, Buyruk Paleti'nden ya da `yazi_buyut` alanına
verilen başka bir kısayolla büyütülür.

`Ctrl+Shift+Enter` çok satırlı metni köşeli yapıştırmayı açan programlara (Claude Code, Git Bash)
ve `PS C:\…>` istemindeki PowerShell'e çalıştırmadan ekler. CMD'de ve istemi tanınmayan
kabuklarda yalnız tek satır eklenir; çok satırlı metin kutuda kalır.

Varsayılan eşlemeler kabuğun `Ctrl+C`, `Ctrl+D`, `Ctrl+R` ve `Ctrl+L` gibi tuşlarını korur.
`ucbirim.toml` içindeki `[kisayollar]` bölümü şu alanları değiştirir: `sonraki_sekme`,
`onceki_sekme`, `yeni_sekme`, `sekme_kapat`, `kopyala`, `yapistir`, `secimden_yapistir`,
`buyruk_paleti`, `ayarlar`, `hakkinda`, `gecmiste_ara`, `gecmiste_geri_ara`,
`dizin_secerek_yeni_sekme`, `yatay_bol`, `dikey_bol`, `akilli_bol`, `yazi_buyut`,
`yazi_buyut_es`, `yazi_kucult`, `yazi_sifirla` (değer örneği: `"Ctrl+Shift+T"`). Tablodaki öteki
eşlemeler (`Ctrl+1..9`, `Ctrl+Shift+1..9`, `Ctrl+Shift+F2..F12`, `J/K/M/N/I/A/L/Y/G/E`, `Ctrl+S`,
yapıştırma onayı ve arama tuşları) sabittir. Buyruk
Paleti’nde aramayla tek sonuca kaldığınızda `Enter` o sonucu çalıştırır. Bu yol, numaralı
kısayolların dışındaki kabuk profillerinde de kullanılabilir.

Alt dizin çubuğundaki `★` geçerli dizini yer imlerine ekler. **Yer İmleri** listesinden
bir dizin seçmek, mevcut oturumu değiştirmeden o dizinde varsayılan kabukla yeni bir sekme
başlatır. Listeden başka bir klasör de eklenebilir; **Kaldır** yalnızca yer imini siler.
Liste `ucbirim.toml` yanında `dizin-yer-imleri.toml` dosyasında ayrı saklanır.

### Ayarlar ve yerel yazı tipleri

**Arayüz Dili / Interface Language:** Ayarlar’da **Türkçe** veya **English** seçin; `Ctrl+S` ile kalıcı yapın. Eski ayarlar Türkçe kalır. Kabuk çıktısı ve köprü komutları bu seçime göre değiştirilmez.

Windows’ta tercihler `%APPDATA%/kilim-ucbirim/ucbirim.toml` altında tutulur. Ayarlar açıkken `Ctrl+S` kaydeder. Monospace yazı tipi terminal ızgarasına uygulanır. İsteğe bağlı **Morpheus Türkçe** ise yalnız sekme başlıkları içindir: kullanma hakkınız olan `MORPHEUS-TR.ttf` dosyasını aynı ayar klasörünün altındaki `fontlar/` dizinine koyup uygulamayı yeniden açın ve seçeneği Ayarlar’dan etkinleştirin. Morpheus ikiliye ve depoya dahil edilmez.

Ayarlar penceresindeki seçeneklerin çoğu `ucbirim.toml` içinde düz alan olarak durur; dosya her kayıtta geçici dosya + yeniden adlandırma ile bütün olarak yazılır.

| Alan | Varsayılan | Not |
|---|---|---|
| `arayuz_dili` | `"tr"` | `"tr"` ya da `"en"` |
| `yazi_tipi` / `yazi_boyutu` | `"Cascadia Mono"` / `13.5` | boyut 8–36 |
| `varsayilan_kabuk` / `varsayilan_dizin` | boş | dizin boşsa Masaüstü → kullanıcı klasörü → geçici klasör; System32 hiç kullanılmaz |
| `kaydirma_gecmisi` | `10000` | 500–100000 satır |
| `cok_satirli_yapistirma_onayi` | açık | çok satırlı yapıştırmada onay penceresi |
| `gpu_arka_ucu` | DirectX 12 | Vulkan isteğe bağlıdır; açılamazsa DirectX 12’ye düşer |
| `terminal_zemin_rengi` / `terminal_zemin_opakligi` | tema rengi / `100` | `[r, g, b]` / 0–100 |
| `sekme_kenarlik_rengi` | Firuze | Firuze ya da Akik |
| `kopru_etkin` | `false` | komut köprüsü |
| `yazma_satiri` | `false` | alttaki çok satırlı yazma satırı |
| `dikte_kipi` | `parcali` | sesle yazma: `parcali` uzun konuşmayı duraklamalarda çevirir, `toplu` bitince bir kerede, `konusurken` söz sürerken yazar |
| `secince_kopyala` | `true` | seçilen metni kendiliğinden panoya alma |
| `uygulama_sekmesi` | `one_gecir` | başka programın açtığı konsol: `one_gecir`, `arka_planda`, `gizli` |
| `tek_pencere` | `true` | sonraki açılışlar açık pencerede sekme olsun (yeniden başlatınca geçerli) |
| `tepsi_simgesi` | `true` | tepside tesbih boncuğu |
| `is_bildirimi` | `true` | uzun iş bitince haber ver |
| `kapatinca_tepsiye` | `false` | pencere kapanınca sekmeler tepside sürsün |
| `[[ozel_kabuklar]]` | yok | `id`, `ad`, `program`, `argumanlar`, `baslangic_dizini` |

### Sesle yazma

Yazma satırındaki **Konuş** düğmesi (`Ctrl+Shift+Space`) mikrofonu açar; yeniden basınca söz yazıya çevrilip satıra eklenir. Kendiliğinden gönderilmez. Ses diske yazılmaz ve bilgisayardan çıkmaz: çeviriyi yerelde çalışan [whisper.cpp](https://github.com/ggml-org/whisper.cpp) yapar.

Motor ve model Kilim’le gelmez. `%LOCALAPPDATA%\kilim-ucbirim\dikte` klasörüne şunları koyun:

- `whisper-server.exe` ve yanındaki DLL’ler (ekran kartı için Vulkan derlemesi önerilir),
- `model.bin`: bir GGML whisper modeli; Türkçe için `ggml-large-v3-turbo-q5_0.bin` önerilir,
- `vad.bin` (isteğe bağlı, önerilir): [konuşma algılama modeli](https://huggingface.co/ggml-org/whisper-vad) `ggml-silero-v5.1.2.bin`. Sessiz yerler ayıklanır; motor sessizlikte söz uydurmaz.

Model ilk konuşmada yüklenir, 6 dakika kullanılmazsa bellekten çıkar. Bir kayıt en çok 5 dakika sürer.

20 saniyeyi aşan konuşma, siz konuşurken duraklamalardan bölünüp çevrilir; bitirince beklenecek az söz kalır. Bütün sözün bir kerede, bağlamı bölünmeden çevrilmesi için Ayarlar’dan **Bitince toplu çevir** seçilir.

**Konuşurken yaz** seçilirse söz, yazma satırının üstünde soluk ön yazı olarak belirir ve birkaç saniyede bir yenilenir; duraklayınca o bölüm kesinleşip satıra geçer. Yetişebilmek için hep `model-hizli.bin` kullanılır (Türkçe için `ggml-small-q5_1.bin`).

Bu seçenekler Ayarlar’dadır; **Konuş** düğmesini 1,5 saniye basılı tutunca da açılır.

### Komut köprüsü (`kilim-kopru`)

Ayarlar → **Komut köprüsü** işaretlendiği anda köprü çalışan oturumda başlar (kalıcı olması için `Ctrl+S`). Köprü yalnız `127.0.0.1` üzerinde rastgele bir kapıyı dinler; her başlangıçta yeni bir 64 haneli jeton üretir ve bağlantı bilgisini `%APPDATA%\kilim-ucbirim\kopru.json` dosyasına yazar. `kilim-kopru.exe` bu dosyayı okuyarak bağlanır:

```sh
kilim-kopru durum                       # köprü ayakta mı
kilim-kopru liste                       # bölme kimliği, durum, başlık, dizin (sekmeyle ayrılmış)
kilim-kopru calistir <bolme> <buyruk...> [--zaman-asimi ms] [--sessizlik ms] [--en-cok-bayt n]
kilim-kopru yaz <bolme> <metin...>      # Enter göndermeden metin yazar
kilim-kopru oku <bolme> [bas] [--en-cok-bayt n]
```

`calistir` çıktı `--sessizlik` (varsayılan 350 ms) kadar durunca biter; toplam bekleme `--zaman-asimi` ile sınırlıdır (varsayılan 30 000, en çok 120 000 ms), döndürülen çıktı `--en-cok-bayt` ile (varsayılan 65 536, en çok 262 144). Çıkış kodu hatada `2`, zaman aşımında `3`’tür.

### Windows varsayılan uçbirimi (deneysel)

`ucbirim-devralma` sandığı Windows’un konsol devralma arabirimini (`ITerminalHandoff3`) uygular: başka bir programın açtığı konsol, çalışan Kilim penceresinde yeni sekme olarak açılır. Bunu etkinleştiren `betikler/varsayilan-ucbirim-kur.ps1` yalnız `HKCU` altına yazar, önce mevcut ayarı `%LOCALAPPDATA%\kilim-ucbirim\` altına yedekler ve Windows Terminal’in kurulu olmasını ister (konsol tarafı ondan gelir). İkilinin yolunu `-Exe <yol>` ile verin; geri almak için `betikler/varsayilan-ucbirim-kaldir.ps1`. Bu entegrasyon genel kurulumun parçası değildir.

## Kurulum

**Hedef:** Windows 10/11 x64, MSVC Rust araç zinciri (Rust 2024 sürümü, yani en az 1.85; 1.99 ile sınanıyor) ve DirectX 12 destekleyen güncel bir ekran sürücüsü. Vulkan yalnız Ayarlar’dan seçilirse denenir. İlk genel ikili paket henüz yayımlanmadı. Rust aracının yanı sıra Visual Studio Build Tools’un C++ bileşenleri ve Windows SDK gerekir. İlk derleme ağ ister: `kilim-tema` ve yamalı `wgpu` ailesi git depolarından indirilir.

```sh
git clone --branch kilim-ucbirim https://github.com/Ercaner1988/kilim-ucbirim.git
cd kilim-ucbirim
cargo build --locked --release -p kilim-ucbirim -p kilim-kopru-cli
cargo test --locked --workspace
```

`target/release/` altında `kilim-ucbirim.exe` (uygulama) ve `kilim-kopru.exe` (isteğe bağlı CLI) oluşur. Uygulama taşınabilir çalışır; varsayılan Windows uçbirimini değiştirmek gerekmez. `betikler/` altındaki deneysel varsayılan uçbirim entegrasyonu ([ayrıntı](#windows-varsayılan-uçbirimi-deneysel)) genel kurucunun parçası değildir. Arayüz sınamaları (`egui_kittest`) wgpu ile çizer; ekran kartı olmayan ortamda bunlar çalışmayabilir.

## Bağımlılıklar

- `alacritty_terminal` 0.26 (crates.io) — VT/ANSI ve terminal durum modeli (Apache-2.0).
- `egui`, `eframe`, `wgpu` — arayüz ve çizim. `wgpu`, `wgpu-core`, `wgpu-hal`, `wgpu-types`, `naga` ve `naga-types`, `[patch.crates-io]` ile `gfx-rs/wgpu` deposunun `2508e37` commit’ine sabitlenmiştir.
- `kilim-tema` — tema ve varlıklar; git deposundan sabit commit ile alınır.
- Windows ConPTY ve Win32 — kabuk oturumları ve pencere entegrasyonu.
- Inter — SIL Open Font License 1.1; [lisans metni](crates/kilim-pencere/assets/fonts/LICENSE.txt).

<!-- kapi-belge:bagimliliklar:start -->
| Bağımlılık | Bildirilen sürüm |
|---|---|
| `eframe` | `{ version = "0.37.0", default-features = false, features = ["wgpu", "default_fonts", "accesskit", "clipboard"] }` |
| `egui` | `{ version = "0.37.0", features = ["monochrome_emoji_fonts"] }` |
| `egui_kittest` | `{ version = "0.37.0", features = ["wgpu"] }` |
| `kilim-tema` | `{ git = "https://github.com/Ercaner1988/kilim-tema", rev = "116e971546131f73c9527e7ff38fee075fa49a99" }` |
| `pollster` | `1` |
| `raw-window-handle` | `0.6` |
| `serde` | `{ version = "1", features = ["derive"] }` |
| `serde_json` | `1` |
| `toml` | `0.8` |
| `thiserror` | `2` |
| `rfd` | `{ version = "0.17", default-features = false }` |
| `windows-sys` | `{ version = "0.61.2", features = ["Win32_Foundation", "Win32_Graphics_Dwm", "Win32_Graphics_Gdi", "Win32_System_Console", "Win32_System_LibraryLoader", "Win32_System_Threading", "Win32_UI_Controls", "Win32_UI_HiDpi", "Win32_UI_Input_KeyboardAndMouse", "Win32_UI_Shell", "Win32_UI_WindowsAndMessaging"] }` |
<!-- kapi-belge:bagimliliklar:end -->

Tablo yalnız çalışma alanı düzeyindeki bağımlılıkları gösterir; sandıklara özgü olanlar (`alacritty_terminal`, `parking_lot`, `polling`, `read-fonts`, `windows`, derleme için `winres`) kendi `Cargo.toml` dosyalarındadır. Kesin revizyonlar ve sürümler [Cargo.toml](Cargo.toml) ve [Cargo.lock](Cargo.lock) dosyalarında bulunur. Proje kodu [MIT](LICENSE) ile dağıtılır; bağımlılıkların ve fontların kendi koşulları vardır.

## Mimari

[![Kilim Uçbirim mimari diyagramı](docs/mimari.svg)](docs/mimari.html)

**[Etkileşimli mimariyi aç](docs/mimari.html)** · GitHub HTML’yi sayfada çalıştırmaz; dosyayı **Raw / Download** üzerinden indirip tarayıcıda açın. Düğümleri seçebilir, haritayı sürükleyip yakınlaştırabilirsiniz. Grafik Archify-Graft’in çalışma alanı indeksinden üretilmiştir; çalışma zamanı yürütme izi değildir.

| Sandık | Sorumluluk |
|---|---|
| `kilim-ucbirim` | Windows masaüstü ikilisinin giriş noktası |
| `kilim-pencere` | Win32 pencere, DPI, başlık denetimleri ve wgpu kurulumu |
| `ucbirim-arayuz` | Sekmeler, Ayarlar, Buyruk Paleti, yer imleri ve köprü bağlama |
| `ucbirim-tuval` | Terminal ızgarası, bölmeler, VT girdisi ve font kurulumu |
| `ucbirim-cekirdek` | ConPTY, Alacritty çekirdeği, kabuk algılama ve OSC dizin izleme |
| `ucbirim-ayar` | TOML, kısayollar ve dizin yer imleri |
| `ucbirim-devralma` | Windows uçbirim devralma katmanı |
| `ucbirim-kopru` | Yerel köprü protokolü, jeton ve çıktı tamponu |
| `kilim-kopru-cli` | `kilim-kopru.exe` yerel istemcisi |

## Yenilikler

Henüz bir GitHub Release yayımlanmadı; aşağıdakiler `kilim-ucbirim` dalındadır.

- Tek pencere: yeni açılışlar ve başka programların konsolları açık pencerede sekme olur.
- Yazma satırı, seçince kopyalama, görsel yapıştırma, tepsi simgesi ve gizli sekmeler.
- Onaylı “Olduğu Gibi Yapıştır” 1200 karakterden uzun metni artık kesmiyor.
- Dizin yer imleri, fare ipuçlarında kısayol keşfi, ayar kayıt geri bildirimi, aynı karede sıralı klavye girdisi ve yerel Morpheus başlık seçeneği.
- Türkçe / English arayüz dili.
- Yerel komut köprüsü ve `kilim-kopru` istemcisi; köprü çıktısı ANSI denetim dizilerinden arındırılır.
- Deneysel Windows varsayılan uçbirim devralması (`ITerminalHandoff3`).
- Sekme başlığında tam program yolu yerine program adı.
- Claude Code gibi uygulamalar için eşzamanlı güncelleme (DEC 2026) düzeltmesi; fare seçimi basılan hücreden başlar; yoğun çıktıda uçbirim kilidi kısa tutulur.

- [Arayüz yol haritası ve canlı doğrulama listesi](ARAYUZ-YOL-HARITASI.md)
- [Alacritty, WezTerm ve Rio karşılaştırması ve yayın kapıları](docs/yayin-karsilastirmasi.md)

<!-- kapi-belge:kaynak=751a84f228156e41 -->
