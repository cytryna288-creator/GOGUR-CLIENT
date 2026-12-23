# Voxel Launcher

Launcher Minecraft: Java Edition (Tauri 2 + React + TypeScript + Rust + SQLite).

> NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.

## Uruchomienie

Wymagania: [Rust](https://rustup.rs), Node.js 22+ oraz [zależności Tauri](https://tauri.app/start/prerequisites/)
(na Windows: „Microsoft C++ Build Tools” i WebView2).

```bash
npm ci
npm run tauri dev     # tryb deweloperski
npm run tauri build   # instalator w src-tauri/target/release/bundle
```

Bez własnego komputera z Rustem: wgraj projekt na GitHub — workflow `build` zbuduje
instalatory dla Windows, Linux i macOS (zakładka Actions → Artifacts).

## Konfiguracja właściciela (zmienne ustawiane przed budowaniem)

Wszystkie te wartości są publiczne. Na GitHubie: Settings → Secrets and variables → Actions → Variables.

| Zmienna | Do czego |
|---|---|
| `VOXEL_MSA_CLIENT_ID` | logowanie Microsoft (bez tego gra się nie uruchomi) |
| `VOXEL_ADMIN_PUBKEY` | panel administratora |
| `VOXEL_CONFIG_URL` | adres https pliku `launcher-config.json` (aktualności, YouTube, Discord) |
| `VOXEL_UPDATE_URL`, `VOXEL_UPDATE_PUBKEY` | aktualizacje launchera |

PowerShell: `$env:VOXEL_MSA_CLIENT_ID="..."`; bash: `export VOXEL_MSA_CLIENT_ID=...`.

### 1. Logowanie Microsoft
1. portal.azure.com → App registrations → New registration, typ kont: **Personal Microsoft accounts only**.
2. Authentication → **Allow public client flows: Yes**. Sekret klienta nie jest potrzebny.
3. Skopiuj *Application (client) ID* do `VOXEL_MSA_CLIENT_ID`.
4. **Nowe aplikacje muszą dostać od Mojang zgodę na API Minecrafta** (formularz: https://aka.ms/mce-reviewappid).
   Do czasu akceptacji logowanie kończy się błędem 403.

### 2. Administrator
```bash
npm run admin:keygen   # tworzy admin.key i wypisuje VOXEL_ADMIN_PUBKEY
```
W zakładce Administrator wskaż `admin.key`, edytuj treści, kliknij „Podpisz i eksportuj”
i wgraj plik pod `VOXEL_CONFIG_URL` (np. GitHub Pages lub raw.githubusercontent.com).
Launchery sprawdzają podpis, więc bez klucza nikt nie podmieni linków. `admin.key` trzymaj tylko u siebie.

### 3. YouTube
Kolejność źródeł: proxy → klucz API zapisany w magazynie systemu (komputer administratora) → publiczny kanał RSS.
Klucza nie da się bezpiecznie dołączyć do rozdawanej aplikacji, dlatego dla Data API u wszystkich
użytkowników wdróż `scripts/youtube-proxy-worker.js` (Cloudflare Workers) i podaj jego adres w panelu.

### 4. Aktualizacje
```bash
npx tauri signer generate -w updater.key
```
Klucz publiczny → `VOXEL_UPDATE_PUBKEY`; prywatny → sekret GitHub `TAURI_SIGNING_PRIVATE_KEY`
(i `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`). `VOXEL_UPDATE_URL` wskazuje plik `latest.json`
w formacie updatera Tauri: https://tauri.app/plugin/updater/. Workflow tworzy podpisane paczki;
`latest.json` i paczki publikujesz sam (np. w GitHub Releases).

## Testy

```bash
cargo test --manifest-path src-tauri/Cargo.toml                                   # bez sieci
cargo test --manifest-path src-tauri/Cargo.toml --test online -- --ignored --test-threads=1   # pobiera i startuje grę
```

## Architektura

```
src-tauri/src/
  minecraft/    manifest, biblioteki, zasoby, Java, loadery, linia poleceń
  launcher/     instalacje i proces gry
  downloads/    równoległe pobieranie z sumami kontrolnymi
  mods/         pliki modów, metadane, konflikty, Modrinth
  accounts/     Microsoft (device code), szyfrowane tokeny, offline
  performance/  profile JVM, RAM, options.txt
  admin/        podpisana konfiguracja i uprawnienia
  youtube/ discord/ updater/ settings/ database/
  commands.rs   jedyne API dostępne z interfejsu
src/            React: pages/ components/ hooks/ services/ styles/
```

## Znane ograniczenia
- Brak licznika FPS w launcherze: wymagałby wstrzykiwania kodu do gry. Gra pokazuje FPS pod F3.
- Konflikty modów wynikają z deklaracji w plikach modów; biblioteki wbudowane (jar-in-jar) mogą dać fałszywe ostrzeżenie.
- NeoForge dla 1.20.1 (stare nazewnictwo) nie jest obsługiwany — użyj Forge.
- Bardzo stare instalatory Forge (ok. 1.13–1.16) mogą nie przyjąć instalacji bez okna.
- Komunikaty błędów z backendu i panel administratora są tylko po polsku.
- Jedna gra naraz; jedno konto Microsoft.
