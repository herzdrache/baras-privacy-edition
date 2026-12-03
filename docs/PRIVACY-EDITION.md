# BARAS Privacy Edition · v2026.12.3

[English](#english) · [Deutsch](#deutsch)

## English

### Windows and OBS

[Download the Windows x64 installer and its SHA-256 checksum](https://github.com/herzdrache/baras-privacy-edition/releases/tag/privacy-v2026.12.3).

The Windows installer is built in `target/release/bundle/nsis/`. To run the standalone executable at `target/release/baras-privacy.exe`, keep the accompanying parser executable beside it. The Windows app and installer use the orange icon. The mascot beside the Privacy Edition label uses its green Santa-hat variant during December, based on the computer's local date. BARAS Privacy Edition uses its own application identity and stores BARAS data under `%APPDATA%\baras-privacy`. The upstream updater is disabled.

| Windows app icon | December mascot in BARAS |
| --- | --- |
| <img src="../app/src-tauri/icons/privacy.png" alt="Orange Windows app icon" width="96"> | <img src="../app/assets/privacy-santa-green.png" alt="Green BARAS mascot with Santa hat" width="96"> |

Open **Settings → OBS Privacy** and enable **Overlay Streaming Source**. Choose **Copy OBS URL** and paste it into the OBS Browser Source. Keep the existing URL when reusing the same Privacy profile and port. Copy a new URL when moving to a different profile or rotating the token. Enter the dimensions of your OBS canvas, for example 2560 × 1440. Enable the desired overlays in BARAS. Load a combat log copied into a dedicated test folder and select an encounter to populate the meters. The privacy settings apply to this browser source. Window and display captures show the respective local content. Notes, alerts, Timers A/B and the PvP scorecard stay local.

The URL contains a private access token after the fragment marker. Keep it out of screenshots, messages and shared OBS scene exports. The token persists across restarts and OBS sends it in an Authorization header to the local server.

- **Open profile folder** opens the active Privacy data folder where BARAS keeps the token file obs-access-token. On Windows the standard folder is %APPDATA%\baras-privacy. The isolated Windows launcher stores its test profile in the profile folder beside the launcher.
- **Renew OBS key** creates a replacement, revokes the previous key on the running OBS listener and copies the new URL. Paste it into every OBS browser source using this profile.
- **Copy OBS URL** copies the current full browser-source address. You can use it again if the automatic clipboard write is unavailable.

### Role names and symbols

The OBS meter presets remain available. In custom meter templates the OBS browser source shows metric variables and simple punctuation. The local overlays also show literal text in the template.

| Damage dealer | Tank | Healer |
| --- | --- | --- |
| ![SWTOR damage dealer symbol](../app/assets/icons/role/icon_dps.png) | ![SWTOR tank symbol](../app/assets/icons/role/icon_tank.png) | ![SWTOR healer symbol](../app/assets/icons/role/icon_heal.png) |
| `DamageDealer {n}` | `Tank {n}` | `Heal {n}` |

Check **Show SWTOR role icons in OBS meters** to use the bundled icons. The symbols appear before aliases and visible names when the player's role is known. For custom emoji instead, leave the checkbox off and enter templates such as `⚔️ Dealer {n}`, `🛡️{n}` and `💊{n}`. Without `{n}`, BARAS appends the number after a space. Leading symbols in a template are also used before revealed names. Enable both options only if you want both symbols. Click **Save player aliases** to apply and store your choices.

### Name visibility

In BARAS, enter **Rearrange raid frames** and click **OBS** beside the magnifier. The menu stays local.

| Mode | OBS output |
| --- | --- |
| **Anonymize other players** | Your character's name and aliases for every other player |
| **Show selected names** | Your character's name and the individual names you reveal |
| **Show all names** | Every player's name |

In **Show selected names**, click a player to switch between **Alias** and **Name shown**. The menu lists the players from the current combat metrics when available. Choosing **Anonymize other players** revokes every individual selection. Returning to **Show selected names** starts with all other players aliased. Individual selections also reset when a different log file opens or when BARAS restarts. **Note: No players detected** means the raid frame is empty. The modes remain available. Under **OBS privacy language**, choose **English** or **Deutsch**, then save.

![OBS raid frame in Show selected names mode](raid-auswahl-obs.png)

The local test character and Test Striker are visible. The tank and healer have aliases.

#### Example with four test players

![All four test names visible in OBS](raid-auswahl-alle-freigegeben.png)

With **Show selected names** active, all three teammates have been individually revealed.

![Two test players shown by alias in OBS](raid-auswahl-zwei-aliase.png)

Clicking Test Striker and Test Medic switches them back to **Alias**. OBS still shows Test Vanguard (your character) and Test Sentinel by name. The local raid frame continues to show all four names.

### Windows test build with fictional players

From the repository root on Windows x64, build the debug app with the separate Tauri test identity. The build uses the same frontend build command as the release.

```powershell
cargo build --locked -p baras-parse-worker
New-Item -ItemType Directory -Force 'app/src-tauri/binaries' | Out-Null
Copy-Item 'target/debug/baras-parse-worker.exe' 'app/src-tauri/binaries/baras-parse-worker-x86_64-pc-windows-msvc.exe'
cargo tauri build --debug --no-bundle --ci --config scripts/tauri-privacy-test.json

$testPackage = 'target/privacy-test-package'
New-Item -ItemType Directory -Force "$testPackage/app" | Out-Null
Copy-Item 'scripts/Start-Privacy-Test.cmd' $testPackage
Copy-Item 'target/debug/baras-privacy.exe', 'target/debug/baras-parse-worker.exe', 'target/debug/definitions', 'target/debug/icons', 'LICENSE.txt' "$testPackage/app" -Recurse
```

Double-click **Start-Privacy-Test.cmd** in the test package. It creates a separate profile alongside the launcher and activates fictional raid players in a debug build. Use **Start-Privacy-Test.cmd -WithoutFictionalRaid** to use the same test profile without the fixture. The test build uses OBS port 47685. In a separate OBS preview scene, paste the private URL copied from the test window.

Use **Rearrange raid frames → OBS** to test a local player, a second damage dealer, a tank and a healer. Reveal two teammates. Then select **Anonymize other players** and return to **Show selected names**. Both players stay aliased until you explicitly reveal them again. To test a populated meter, load a disposable combat-log copy from the test profile's log folder and choose an encounter. The menu then lists the combat metrics roster. SWTOR raid-frame matching via the magnifier is checked separately in game.

## Deutsch

### Windows und OBS

[Windows-x64-Installer und SHA-256-Prüfsumme herunterladen](https://github.com/herzdrache/baras-privacy-edition/releases/tag/privacy-v2026.12.3).

Der Windows-Installer liegt nach dem Bauen unter `target/release/bundle/nsis/`. Die einzeln gebaute EXE liegt unter `target/release/baras-privacy.exe`. Zum manuellen Start der einzelnen EXE gehört die Parser-EXE in denselben Ordner. Unter Windows sind das App- und das Installersymbol orange. Neben dem Schriftzug Privacy Edition erscheint im Dezember die grüne BARAS-Figur mit Weihnachtsmannmütze. Maßgeblich ist das lokale Datum des Rechners. Die Edition verwendet eine eigene Anwendungskennung, speichert BARAS-Daten unter `%APPDATA%\baras-privacy` und hat den Updater des Originals deaktiviert.

Öffne **Settings → OBS Privacy** und aktiviere **Overlay Streaming Source**. Wähle **OBS-Link kopieren** und füge die Adresse in die OBS-Browserquelle ein. Mit demselben Privacy-Profil und Port bleibt die bisherige URL gültig. Kopiere bei einem Profilwechsel oder nach einer Schlüsselrotation eine neue Adresse. Verwende die Abmessungen deiner OBS-Leinwand, etwa 2560 × 1440. Aktiviere die gewünschten BARAS-Overlays und öffne einen Kampf aus einer Kampflog-Kopie. Die Anonymisierung gilt für diese Browserquelle. Fenster- und Bildschirmaufnahmen zeigen die jeweilige lokale Darstellung. Notizen, Warnungen, Timer A/B und die PvP-Scorecard bleiben in der lokalen Anzeige.

Die Adresse enthält hinter dem Fragmentzeichen einen privaten Zugriffsschlüssel. Gib die vollständige Adresse nur an deine OBS-Browserquelle weiter. Der Schlüssel bleibt über Neustarts gültig.

- **Profilordner öffnen** öffnet den aktiven Privacy-Datenordner mit der Datei obs-access-token. Unter Windows liegt das Standardprofil unter %APPDATA%\baras-privacy. Der Windows-Teststarter nutzt den Ordner profile direkt neben der CMD.
- **Schlüssel erneuern** erzeugt einen neuen Zugriffsschlüssel, sperrt den bisherigen Schlüssel am laufenden OBS-Dienst und kopiert die neue Adresse. Füge sie anschließend in jede betroffene OBS-Browserquelle ein.
- **OBS-Link kopieren** kopiert die aktuelle vollständige Adresse erneut, etwa wenn die automatische Zwischenablage nach dem Erneuern unterbunden wurde.

### Rollen und Vorlagen

OBS übernimmt Metrikvorlagen und zeigt Zahlenwerte und einfache Satzzeichen aus individuellen Vorlagen. Die lokalen Overlays zeigen auch den frei eingegebenen Text.

Die [Beispielbilder oben](#role-names-and-symbols) zeigen die mitgelieferten SWTOR-Symbole für DD, Tank und Heiler. Aktiviere **Show SWTOR role icons in OBS meters**, um diese vor Alias oder sichtbarem Namen einzublenden. Für eigene Emojis kannst du die Option ausgeschaltet lassen und etwa `⚔️ Dealer {n}`, `🛡️{n}` und `💊{n}` verwenden. `{n}` steht für die Nummer je Rolle. Ohne Platzhalter wird sie mit Leerzeichen angehängt. Ein Symbol am Vorlagenanfang erscheint auch vor freigegebenen Namen. Mit beiden Optionen können beide Symbole sichtbar sein.

Wähle **Deutsch** unter **OBS privacy language** und speichere mit **Save player aliases**. Die Sprachwahl betrifft das Raidframe-Namensmenü und den Standardalias bei unbekannter Rolle.

### Namen freigeben

Öffne im Raidframe-Modus **Anordnen** den Button **OBS** neben der Lupe. Das Menü bleibt lokal.

- **Mitspieler anonymisieren** zeigt deinen Namen und Aliasse für alle Mitspieler.
- **Auswahl anzeigen** zeigt deinen Namen und einzeln freigegebene Namen. Klicke einen Mitspieler an, um zwischen **Alias** und **Name sichtbar** zu wechseln. Das Menü zeigt bei geladenen Kampfdaten die Spieler aus den aktuellen Metriken. **Mitspieler anonymisieren** widerruft alle Einzelfreigaben. Wenn du danach zu **Auswahl anzeigen** wechselst, bleiben alle Mitspieler als Alias sichtbar, bis du einzelne Namen erneut freigibst. Auch beim Wechsel der Logdatei und beim Neustart werden die Einzelfreigaben zurückgesetzt.
- **Keine anonymisieren** zeigt alle Namen.

**Hinweis: Keine Spieler erkannt** bedeutet, dass das Raidframe noch leer ist. Mit dem [isolierten Testprofil](#test-with-fictional-players) kannst du vier erfundene Charaktere anzeigen und die Modi sowie Einzelfreigaben offline in OBS prüfen. Die tatsächliche Zuordnung der Raidplätze per Lupe wird im Spiel geprüft. Der isolierte Windows-Testbuild verwendet für die OBS-Vorschau Port 47685. Übernimm dafür die private URL aus dem Testfenster in eine eigene OBS-Testszene.

![OBS-Raidframe im Modus Auswahl anzeigen](raid-auswahl-obs.png)

Der eigene Testcharakter und der freigegebene Test Striker sind sichtbar. Tank und Heiler erscheinen als Alias.

#### Beispiel mit vier Testspielern

![Vier sichtbare Testnamen in OBS](raid-auswahl-alle-freigegeben.png)

Unter **Auswahl anzeigen** sind alle drei Mitspieler einzeln freigegeben.

![Zwei Testspieler mit Alias in OBS](raid-auswahl-zwei-aliase.png)

Ein Klick auf Test Striker und Test Medic setzt beide wieder auf **Alias**. OBS zeigt weiterhin Test Vanguard (deinen Charakter) und Test Sentinel namentlich. Im lokalen Raidframe bleiben alle vier Namen sichtbar.

### Testdateien und Änderungen

Die Anleitung für den [isolierten Windows-Testbuild](#windows-test-build-with-fictional-players) enthält den Build und den versionierten CMD-Starter. Starte die CMD aus dem Testpaket. Sie legt ein eigenes Profil an und öffnet die OBS-Testquelle auf Port 47685. Freigabe und Widerruf lassen sich mit erfundenen Charakteren prüfen. Beim Laden einer Kampflog-Kopie zeigt das Menü die Teilnehmer des ausgewählten Kampfs an.

Original-BARAS, Privacy-AppData und SWTOR-Kampflogs sind getrennte Datenbereiche. Verwende für Archivieren, Wiederherstellen und Löschen ausschließlich Kampflog-Kopien in einem separaten Testordner. Das Archivieren entfernt die Quelldatei aus dem jeweils eingestellten Kampflogordner und legt sie komprimiert ab. Unter Log Management lässt sich das Privacy-Archiv in einen eigenen Ordner verschieben. Im Testprofil muss dieser unterhalb des Testprofils liegen. Der Umzug erfasst reguläre komprimierte Kampflogs mit Namen wie combat_….txt.zst.

Der Integrationsstand basiert auf BARAS v2026.12.3. Die Privacy-Änderungen umfassen die separate Anwendungskennung und Datenablage, den deaktivierten Updater, die orange Kennzeichnung, die lokal gerenderte OBS-Browserquelle, farbige Emojis, Rollenvorlagen, SWTOR-Rollensymbole für Metrik-Overlays, Englisch/Deutsch und die Namensmodi im Raidframe. Der [BARAS-Changelog](../changelogs/v2026.12.3.md) enthält die Upstream-Änderungen.


### Technische Änderungen und Veröffentlichung

- Die Privacy-Pfade gelten auch für Charakter-Roster, Verlauf, Archiv, Parser-Daten, Caches, eigene Effekte und Begegnungsdefinitionen, Töne, OCR-Modelle und OCR-Debugdateien.
- Die OBS-Quelle lauscht lokal. BARAS zeichnet ihre Bilder separat und leert den Zeichenpuffer vorher. Bei einem Wechsel der Namensfreigaben werden veraltete Bilder verworfen. Die lokale Raidframe-Bedienung bleibt in BARAS.
- Einzelfreigaben nutzen Spieler-ID und Namen und gelten für die aktuelle Logdatei. Die Sprachwahl und Aliasvorlagen werden im Privacy-Profil gespeichert.
- Ein isoliertes Profil kann über BARAS_PRIVACY_TEST_PROFILE angegeben werden. Die vier erfundenen Raidspieler sind auf Debug-Builds beschränkt. Die mitgelieferten Upstream-Parser-Fixtures dienen der Entwicklung. Private Kampflogs, lokale Profile, Roster und Build-Ausgaben gehören nicht in den Fork.
- Der Quellstand basiert auf dem Upstream-Tag `v2026.12.3`. Lizenz und Upstream-Änderungsprotokoll bleiben Teil des Forks.
