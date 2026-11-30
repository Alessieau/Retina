# Atlas Browser

Navigateur privé ultra-léger basé sur **Tauri v2 (Rust)** + **Svelte 5**, inspiré de Safari avec thème clair par défaut, thème sombre swappable et accents bleu liquide.

## Lancer l'application

- **Exécutable compilé (prêt à lancer)** : `src-tauri/target/release/atlas-browser.exe`
- **Mode développement (hot-reload)** :
  ```powershell
  npm run tauri dev
  ```
- **Recompiler en release** :
  ```powershell
  npm run tauri build --no-bundle
  ```

## Fonctionnalités clés

- **Fenêtre sans bordure style macOS** : boutons Rouge / Orange / Vert animés, barre unifiée draggable, coins arrondis DWM Windows 11.
- **Navigation éphémère & faible RAM** :
  - Profil `incognito` natif WebView2 + dossier temporaire balayé automatiquement au démarrage/fermeture et bouton **Brûler session**.
  - **Désactivation d'onglets (Mise en veille)** : détruit totalement la WebView d'un onglet inactif (**0 Mo RAM** par onglet en veille) + `SetMemoryUsageTargetLevel(LOW)` sur les vues en arrière-plan.
- **3 modules intégrés activables à la volée** :
  1. **Bouclier AdBlock & Anti-Tracker** (`adblock-rust` + interception `WebResourceRequested` + masquage CSS cosmétique + nettoyage des paramètres `utm_*`/`fbclid`/`gclid` + anti-fingerprinting).
  2. **Coffre-fort Blindé** (`Argon2id` 64 MiB · `XChaCha20-Poly1305` · effacement RAM `zeroize` · verrouillage auto · copie presse-papier auto-effacée · remplissage manuel dans l'onglet actif).
  3. **Tunnel Réseau, DoH & VPN** : relais local Rust chiffrant le DNS en **DNS-over-HTTPS** (`Mullvad`, `Quad9`, `Cloudflare`), support **Tor (`SOCKS5h` :9050/:9150)**, ou routage vers votre **proxy/VPN personnel (`socks5://` / `http://`)** + audit d'IP de sortie en direct.
- **Design & sensoriel** : animations Apple spring + écran de chargement liquide (`SVG gooey metaball`) + bruitages UI synthétisés via Web Audio API (activables/coupables en 1 clic).

## Raccourcis clavier

- `Ctrl+K` ou `Ctrl+L` : focus barre d'adresse
- `Ctrl+T` : nouvel onglet privé
- `Ctrl+W` : fermer l'onglet actif
