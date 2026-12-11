# Kilim Uçbirim — Başvuru ve İşletim El Kitabı (CHM Kılavuzu)

<p align="center">
  <a href="README.md">🇹🇷 Türkçe</a>
</p>

<p align="center">
  <a href="#ne-işe-yarar"><strong>📖 Belgeler</strong></a> • <a href="LICENSE"><strong>⚖️ Lisans</strong></a>
</p>

---

## 📑 İçindekiler ve Sekmeli Dizin (Index & Navigation)

<details open>
<summary><strong>[Ağaç Dizinini Daralt / Genişlet]</strong></summary>

- [Ne işe yarar](#ne-işe-yarar)
- [Örnek kullanım](#örnek-kullanım)
  - [Varsayılan kısayollar](#varsayılan-kısayollar)
  - [Ayarlar ve yerel yazı tipleri](#ayarlar-ve-yerel-yazı-tipleri)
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
- **Windows kabukları:** PowerShell, CMD, Git Bash ve WSL dahil algılanan profiller. Ayarlarda kabuk seçilmediyse Alacritty’nin `terminal.shell` tercihi okunabilir.
- **Kilim görünümü:** Açık/koyu tema, boncuk düğmeleri, ayarlanabilir renk ve saydamlık, kesirli DPI’da hücre hizası.
- **Yerel komut köprüsü:** `kilim-kopru.exe` ayrı istemcidir. Ayarlarda açıkça etkinleştirilmedikçe köprü kapalıdır; yalnız geri döngüye bağlanır ve bağlantıda jeton ister. Jetonu paylaşmayın. Köprünün erişimi, açık uçbirim oturumlarında komut çalıştırmayı kapsar; yalnız güvendiğiniz yerel istemciler için açın.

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
| Kopyala / yapıştır | `Ctrl+Shift+C` / `Ctrl+Shift+V` |
| Buyruk Paleti | `Ctrl+Shift+P` |
| Ayarlar / Ayarları Kaydet (Ayarlar açıkken) | `Ctrl+,` / `Ctrl+S` |
| Kabuk ve yönetim dizelgesi / Hakkında | `Ctrl+Shift+M` / `Ctrl+Shift+H` |
| Geçmişte ileri / geri arama | `Ctrl+Shift+F` / `Ctrl+Shift+B` |
| Sonraki / önceki arama sonucu (arama açıkken) | `Enter` / `Shift+Enter` |
| Sonraki / önceki bölmeye odaklan | `Ctrl+Shift+N` / `Ctrl+Shift+I` |
| Etkin sekmeyi yeniden adlandır / çoğalt / kapat | `Ctrl+Shift+F2` / `Ctrl+Shift+F3` / `Ctrl+Shift+F4` |
| Sağdaki / diğer sekmeleri kapat | `Ctrl+Shift+F5` / `Ctrl+Shift+F6` |
| Etkin sekmeyi sola / sağa taşı | `Ctrl+Shift+F7` / `Ctrl+Shift+F8` |
| Çalışma dizinini değiştir / Gezginde aç / panoya al / üst dizine geç | `Ctrl+Shift+F9` / `Ctrl+Shift+F10` / `Ctrl+Shift+F11` / `Ctrl+Shift+F12` |
| Tümünü seç / ekranı temizle | `Ctrl+Shift+A` / `Ctrl+Shift+L` |
| Dizin yer imlerini göster / geçerli dizini kaydet | `Ctrl+Shift+J` / `Ctrl+Shift+K` |
| Yapıştırma onayı: olduğu gibi / tek satır / iptal | `Ctrl+Enter` / `Alt+T` / `Esc` |
| Dizin seçerek yeni sekme | `Ctrl+Shift+O` |
| Yatay / dikey / akıllı bölme | `Alt+Shift+-` / `Alt+Shift++` / `Alt+Shift+D` |
| Yazı boyutu | `Ctrl++` / `Ctrl+-` / `Ctrl+0` |

Varsayılan eşlemeler kabuğun `Ctrl+C`, `Ctrl+D`, `Ctrl+R` ve `Ctrl+L` gibi tuşlarını korur.
`ucbirim.toml` içindeki `[kisayollar]` alanları, karşılığı olan eşlemeleri değiştirir. Buyruk
Paleti’nde aramayla tek sonuca kaldığınızda `Enter` o sonucu çalıştırır. Bu yol, numaralı
kısayolların dışındaki kabuk profillerinde de kullanılabilir.

Alt dizin çubuğundaki `★` geçerli dizini yer imlerine ekler. **Yer İmleri** listesinden
bir dizin seçmek, mevcut oturumu değiştirmeden o dizinde varsayılan kabukla yeni bir sekme
başlatır. Listeden başka bir klasör de eklenebilir; **Kaldır** yalnızca yer imini siler.
Liste `ucbirim.toml` yanında `dizin-yer-imleri.toml` dosyasında ayrı saklanır.

### Ayarlar ve yerel yazı tipleri

**Arayüz Dili / Interface Language:** Ayarlar’da **Türkçe** veya **English** seçin; `Ctrl+S` ile kalıcı yapın. Eski ayarlar Türkçe kalır. Kabuk çıktısı ve köprü komutları bu seçime göre değiştirilmez.

Windows’ta tercihler `%APPDATA%/kilim-ucbirim/ucbirim.toml` altında tutulur. Ayarlar açıkken `Ctrl+S` kaydeder. Monospace yazı tipi terminal ızgarasına uygulanır. İsteğe bağlı **Morpheus Türkçe** ise yalnız sekme başlıkları içindir: kullanma hakkınız olan `MORPHEUS-TR.ttf` dosyasını aynı ayar klasörünün altındaki `fontlar/` dizinine koyup uygulamayı yeniden açın ve seçeneği Ayarlar’dan etkinleştirin. Morpheus ikiliye ve depoya dahil edilmez.

## Kurulum

**Hedef:** Windows 10/11 x64, MSVC Rust araç zinciri ve güncel DirectX 12 veya Vulkan sürücüsü. İlk genel ikili paket henüz yayımlanmadı. Rust aracının yanı sıra Visual Studio Build Tools’un C++ bileşenleri ve Windows SDK gerekir.

```sh
git clone --branch kilim-ucbirim https://github.com/Ercaner1988/kilim-ucbirim.git
cd kilim-ucbirim
cargo build --locked --release -p kilim-ucbirim -p kilim-kopru-cli
cargo test --locked --workspace
```

`target/release/` altında `kilim-ucbirim.exe` (uygulama) ve `kilim-kopru.exe` (isteğe bağlı CLI) oluşur. Uygulama taşınabilir çalışır; varsayılan Windows uçbirimini değiştirmek gerekmez. `betikler/` altındaki deneysel Windows entegrasyonu genel kurucunun parçası değildir.

## Bağımlılıklar

- `alacritty_terminal` — VT/ANSI ve terminal durum modeli (Apache-2.0).
- `egui`, `eframe`, `wgpu` — arayüz ve çizim; `kilim-tema` tema ve varlıkları sağlar.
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

Kesin revizyonlar ve sürümler [Cargo.toml](Cargo.toml) ve [Cargo.lock](Cargo.lock) dosyalarında bulunur. Proje kodu [MIT](LICENSE) ile dağıtılır; bağımlılıkların ve fontların kendi koşulları vardır.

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

Bu çalışma ağacında dizin yer imleri, kısayol keşfi, ayar kayıt geri bildirimi, aynı karede sıralı klavye girdisi ve yerel Morpheus başlık seçeneği var. Bunlar bir GitHub Release yayımlandığı anlamına gelmez.

- [Arayüz yol haritası ve canlı doğrulama listesi](ARAYUZ-YOL-HARITASI.md)
- [Alacritty, WezTerm ve Rio karşılaştırması ve yayın kapıları](docs/yayin-karsilastirmasi.md)

<!-- kapi-belge:kaynak=18395fe28a452c57 -->
