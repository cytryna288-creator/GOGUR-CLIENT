// Polish is the source language; the dictionary maps it to English.
const en: Record<string, string> = {
  "Start": "Home", "Wersje": "Versions", "Mody": "Mods", "Wydajność": "Performance", "Konto": "Account", "Ustawienia": "Settings", "Administrator": "Administrator",
  "Witaj": "Welcome", "GRAJ": "PLAY", "Zatrzymaj": "Stop", "Anuluj": "Cancel", "Gra działa": "Game is running", "Gotowy do gry": "Ready to play",
  "Utwórz pierwszą instalację": "Create your first installation", "Ostatnio uruchamiana": "Last played", "jeszcze nic": "nothing yet", "Status": "Status",
  "Aktualności": "News", "Aktualizacje": "Updates", "Brak wpisów.": "Nothing here yet.", "Najnowsze filmy": "Latest videos", "Graj offline": "Play offline",
  "Logowanie": "Signing in", "Sprawdzanie wersji": "Checking version", "Pobieranie Javy": "Downloading Java", "Biblioteki": "Libraries", "Zasoby gry": "Game assets", "Instalacja loadera": "Installing loader", "Uruchamianie": "Starting",
  "Nowa instalacja": "New installation", "Edytuj": "Edit", "Usuń": "Delete", "Folder": "Folder", "Zapisz": "Save", "Nazwa": "Name", "Wersja Minecrafta": "Minecraft version", "Loader": "Loader", "Wersja loadera": "Loader version",
  "Katalog gry (puste = automatyczny)": "Game folder (empty = automatic)", "RAM (puste = globalny)": "RAM (empty = global)", "Argumenty JVM": "JVM arguments", "Własna Java (opcjonalnie)": "Custom Java (optional)", "Wybierz": "Browse",
  "Nie masz jeszcze żadnej instalacji.": "You have no installations yet.", "Usunąć instalację": "Delete installation", "Usunąć też pliki (światy, mody, ustawienia)?": "Also delete its files (worlds, mods, settings)?", "Pokaż wersje testowe (snapshoty)": "Show snapshots",
  "Instalacja": "Installation", "Importuj .jar": "Import .jar", "Szukaj moda…": "Search mods…", "Wszystkie": "All", "Włączone": "Enabled", "Wyłączone": "Disabled", "Z problemami": "With problems", "Brak modów.": "No mods.", "Kopiuj do…": "Copy to…", "Usunąć plik": "Delete file", "Włącz lub wyłącz": "Enable or disable",
  "Pamięć RAM": "Memory", "Zajęte w systemie": "In use on this system", "Zalecane dla gry": "Recommended for the game", "Profile JVM": "JVM profiles", "Użyj": "Use", "Aktywny": "Active",
  "Grafika gry": "Game graphics", "Zasięg renderowania": "Render distance", "Zasięg symulacji": "Simulation distance", "Limit FPS (260 = bez limitu)": "FPS limit (260 = unlimited)", "Jakość grafiki (0 szybka, 2 bajeczna)": "Graphics quality (0 fast, 2 fabulous)", "Cząsteczki (0 wszystkie, 2 minimum)": "Particles (0 all, 2 minimal)", "Płynne przejścia biomów": "Biome blend", "Poziomy mipmap": "Mipmap levels", "Synchronizacja pionowa": "VSync", "Cienie bytów": "Entity shadows", "Pełny ekran": "Fullscreen",
  "bez zmian": "unchanged", "tak": "yes", "nie": "no", "Zastosuj": "Apply", "Przywróć poprzednie": "Restore previous",
  "Profile graficzne": "Graphics presets", "Maks. FPS": "Max FPS", "Zrównoważony": "Balanced", "Jakość": "Quality",
  "Polecane mody optymalizacyjne": "Recommended optimisation mods", "Zainstaluj": "Install", "Pobrać z Modrinth i zainstalować": "Download from Modrinth and install",
  "Licznik FPS pokazuje sama gra po naciśnięciu F3. Zysk zależy od sprzętu — launcher nie obiecuje konkretnych liczb.": "The game shows its own FPS counter on F3. Gains depend on your hardware; no numbers are promised.",
  "Administrator nie ustawił jeszcze kanału.": "No channel has been set yet.", "Odśwież": "Refresh", "Oglądaj": "Watch", "Pokazuję zapisaną listę": "Showing the saved list",
  "Dołącz do społeczności": "Join the community", "Administrator nie dodał jeszcze linku.": "No invite link has been set yet.",
  "Zaloguj przez Microsoft": "Sign in with Microsoft", "Wyloguj": "Sign out", "Wpisz ten kod na stronie Microsoft:": "Enter this code on the Microsoft page:", "Ta kompilacja nie ma skonfigurowanego logowania Microsoft (patrz README).": "This build has no Microsoft sign-in configured (see README).",
  "Tryb offline": "Offline mode", "Nazwa gracza offline": "Offline player name", "Dostępny dopiero po zalogowaniu kontem, które posiada grę.": "Available only after signing in with an account that owns the game.", "Działa w grze pojedynczej i na serwerach offline.": "Works in singleplayer and on offline-mode servers.",
  "Język": "Language", "Motyw": "Theme", "Katalog Minecraft (puste = domyślny)": "Minecraft folder (empty = default)", "Sprawdzaj aktualizacje przy starcie": "Check for updates on start", "Wyczyść cache": "Clear cache", "Zwolniono": "Freed", "Resetuj ustawienia": "Reset settings", "Przywrócić ustawienia domyślne?": "Restore default settings?", "O launcherze": "About", "Wersja aplikacji": "App version", "Dane": "Data", "Zapisano": "Saved",
  "Sprawdź aktualizacje": "Check for updates", "Masz najnowszą wersję": "You are up to date", "Aktualizacje nie są skonfigurowane w tej kompilacji.": "Updates are not configured in this build.", "Dostępna wersja": "Available version", "Pobierz i zainstaluj": "Download and install",
};

let lang = "pl";
export const setLang = (l: string) => { lang = l; document.documentElement.lang = l; };
export const t = (s: string) => (lang === "en" ? en[s] ?? s : s);
