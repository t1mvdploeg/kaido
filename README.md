<p align="center">
  <img src="docs/readme/logo.png" alt="Kaido-logo" width="96">
</p>

<h1 align="center">Kaido</h1>

<p align="center">
  <b>Al je Claude Code- en Codex-sessies als pixelfiguurtjes op een LCD-deck: wie bezig is, klaar is of op jou wacht, zie je in één blik.</b>
</p>

<p align="center">
  <a href="https://github.com/t1mvdploeg/kaido/actions/workflows/ci.yml"><img src="https://github.com/t1mvdploeg/kaido/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licentie-MIT-blue" alt="MIT-licentie"></a>
</p>

<p align="center">
  <img src="docs/readme/hero.gif" alt="Kaido op de deck: één figuurtje per sessie, voor een zon die de status toont" width="100%">
</p>

Kaido maakt van een Mirabox HSV293S (een Stream Deck-kloon met 15 LCD-toetsen) een statusbord voor je AI-codeersessies. Elke sessie krijgt een toets met een eigen figuurtje voor een halve zon. De kleur van de zon is de status: **blauw** bezig, **oranje** wacht op jou, **groen** klaar. Druk op de toets voor de details of om het juiste terminalvenster naar voren te halen. Vraagt een sessie om toestemming, dan keur je dat goed of af vanaf de deck.

Dezelfde sessies staan ook op je scherm: een tray- of menubalkicoon met flyout, een hoofdvenster en Sidekicks die over je taakbalk lopen.

<p align="center">
  <img src="docs/readme/main-window.png" alt="Hoofdvenster met groepen Needs attention, Busy en Done, de wachtende vraag met Approve en Deny en de limieten" width="100%">
</p>

## Installeren

1. Download de installer bij [Releases](https://github.com/t1mvdploeg/kaido/releases): NSIS voor Windows, `.dmg` voor macOS.
2. **Mac:** de app is niet genotariseerd. Probeer hem te openen en kies daarna Systeeminstellingen › Privacy en beveiliging › "Open toch". macOS vraagt dan om rechten voor Toegankelijkheid en Automatisering; die heeft Kaido nodig om het juiste venster te vinden. Na een update kan macOS ze opnieuw vragen: zet ze dan weer aan.
3. **Goedkeuren vanaf de deck:** open Kaido; de setup-checklist toont de hook en kopieert het blok dat in `~/.claude/settings.json` (en voor Codex in `~/.codex/hooks.json`) hoort. Liever met een script? Dat vraagt een kloon van de repo en Node: `node scripts/kaido-hook.mjs install` (ook `status` en `uninstall`; er komt een back-up naast elk bestand, `*.kaido-bak`).
4. **VS Code:** dit vraagt een kloon van de repo en Node: ga naar `vscode-extension/`, draai `npm run package` en dan `code --install-extension kaido-vscode.vsix`.

Sneltoets: `Ctrl+Alt+K` (Windows) of `⌃⌥K` (Mac) haalt de sessie die het langst wacht naar voren.

## Zelf bouwen

Je hebt Node.js en Rust nodig; op Windows ook de MSVC build tools.

```sh
npm install
npm run dev        # Windows
npm run dev:mac    # Mac, na eenmalig scripts/mac-signing.sh
npm run build      # installer in src-tauri/target/release/bundle/
npm test
```

Op de Mac maakt `scripts/mac-signing.sh` één keer een lokaal certificaat, zodat macOS je rechten onthoudt na elke build. Zonder deck werkt de interface ook los in een browser met voorbeeldgegevens: open `ui/index.html?demo=waiting` (ook `quiet`, `many`, `empty`, `together`).

## Wat het doet

- **Op de deck:** één toets per interactieve sessie, met model, effort, context, gebruik en tijd. Goedkeuren, afkeuren, naar het venster springen, een nieuwe sessie starten of Kaido een uur stil zetten. Een zijdisplay met limieten en een klok, en schermbeveiligers.
- **Op je computer:** een trayicoon in de kleur van de dringendste status, een flyout, het hoofdvenster, een kleedkamer (wardrobe) waar elk project een eigen accessoire en kleur krijgt, nachtmodus, en Sidekicks op de taakbalk.

<table>
  <tr>
    <td width="62%" valign="top"><img src="docs/readme/deck-session.png" alt="Sessiepagina op de deck met model, effort, context, gebruik en tijd, plus goedkeuren en afkeuren"></td>
    <td width="38%" valign="top"><img src="docs/readme/flyout.png" alt="Flyout met de wachtende vraag bovenaan, de andere sessies en de limieten"></td>
  </tr>
  <tr>
    <td valign="top"><img src="docs/readme/wardrobe.png" alt="Instellingen van de wardrobe: accessoire en kleur per project"></td>
    <td valign="top"><img src="docs/readme/sidekicks.png" alt="Sidekicks op de taakbalk, één met een vraag in een spreekbel"></td>
  </tr>
</table>

<p align="center">
  <img src="docs/readme/transition.gif" alt="Van bezig naar klaar: de blauwe zon zakt, het figuurtje springt met confetti en een groene zon komt op" width="100%">
</p>

## Hoe het werkt

- **Sessies** komen uit `~/.claude/sessions/` en de transcripten daarin, en voor Codex uit de bestanden onder `~/.codex`. De limieten van Claude zijn optioneel: ze komen uit `~/.claude/usage-limits.json`, dat een statusline-script schrijft (zie `docs/extending.md`). Behalve de optionele samenvatting door Claude Haiku (met een API-sleutel) verlaat niets je computer.
- **Tekenen:** de webview tekent elke toets als beeld en Rust stuurt dat over HID naar de deck, met een eigen kleine driver.
- **Goedkeuren:** een `PermissionRequest`-hook in Claude Code en Codex stuurt het verzoek naar Kaido op `127.0.0.1:5182`. Kaido wacht maximaal 30 seconden op een druk. Is er geen antwoord, of draait Kaido niet, dan verschijnt gewoon de normale vraag in de sessie.

## Wat het niet doet

- Andere decks: alleen de Mirabox HSV293S (USB `5548:6670`) wordt herkend.
- De deck op macOS is nog niet getest; de app zelf draait er wel.
- Kaido neemt nooit uit zichzelf het scherm over: alleen een druk of klik haalt een venster naar voren.

## Voor ontwikkelaars

- [`docs/extending.md`](docs/extending.md): uitbreiden met een widget, een toets of je eigen software voor de deck.
- [`docs/deck-protocol.md`](docs/deck-protocol.md): het protocol van de HSV293S.
- [`crates/kaido-deck`](crates/kaido-deck/README.md): de deck-driver als losse crate.

Licentie: [MIT](LICENSE).

<sub>Clawd is een personage van Anthropic en de Codex-robot is van OpenAI; ze horen bij die bedrijven. Kaido is niet verbonden aan een van beide.</sub>
