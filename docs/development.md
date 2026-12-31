# Development

How the goose works inside, how to run her from the source and where her sounds come from.

## Run it

You need Node and Rust.

- Browser, with a scripted demo agent: `npm install`, `rustup target add wasm32-unknown-unknown`, `npm run web`, then open http://localhost:5173/
- Browser, with a real agent on the same machine: `npm run server`
- Desktop: `npm install`, then `npm run dev`, or `npm run build` for the program in `target/release`

`npm test` checks the words, the settings and her windows. Run it before `cargo test --workspace`, which draws with the typeface it built and runs the agent code against stand-ins for an agent, a model, a tool server and a calendar server. `npm run test:browser` clicks through the page in Firefox and Chromium and leaves pictures of everything she can draw in `target/scene/`. It needs a global `playwright-core` and its browsers.

## Where things are

| Folder | What is in it |
| --- | --- |
| `crates/core` | The goose herself: how she moves, what she gets up to and how she is drawn. She knows no clock, file or network and gets everything from the program around her. |
| `crates/desktop` | The program for the desktop. It draws her on a transparent window with the graphics card. Tauri shows the settings, the bubble, the menu and the choice of a helper, each in a process of its own. |
| `crates/web`, `src/web.js` | The same goose on a web page |
| `crates/server` | Serves that page and runs the agent behind it |
| `crates/brain` | Talks to agents, tools and calendars, on the desktop and on the server |
| `crates/sight` | The tool server behind `desktop-goose-unleashed --sight`, which shows a brain the windows of the computer |
| `src/` | The pages with their pictures, sounds and words |
| `settings/`, `ui/` | The settings and her own windows, written in Vue |

## How she talks to agents

`crates/brain` holds everything that talks to an agent, and `catalog.rs` lists them. The settings have their own list in `settings/agents.js`, with the command they suggest and what to warn about, so a new agent goes into both.

- `claude.rs` speaks stream-json with Claude Code. A hook makes it ask before every tool call.
- `acp.rs` speaks the [Agent Client Protocol](https://agentclientprotocol.com) with all other command line agents. The protocol leaves it to the agent when to ask, so the catalog names the strictest mode of each one, and she refuses an agent that will not enter it.
- `chat.rs` gives models behind an OpenAI-compatible API four tools (list, read, write, run) and whatever is in the toolbox.
- `painter.rs` lets a service with OpenAI's picture API make pictures. A model has that as one more tool. An agent gets it from `easel.rs`, a tool server inside the running task, and starts this program with `--easel` to reach it.
- `attachments.rs` puts the files of a task into `attachments` in the work folder and lists their paths below the prompt. A model behind `chat.rs` reads the beginning of every text file right there. Miniassistant works on a machine of its own, so it gets the text but no path. The page takes eight things at once, four of them as pictures, with 20 MB for a file and 50 MB for all files together. The server takes 100 MB in one message, and base64 makes everything a third longer.

Keys go into the keyring of the system. A server keeps them in `goose-keys.json`, a file only its user can read, and so does a Linux desktop without a keyring. Files land in `goose-work` in your home folder, on a server in the folder it was started from.

## How she gets into the browser

`crates/web` compiles the goose from `crates/core` to WebAssembly and draws her on a canvas over the page. `npm run wasm` builds it into `target/pages/wasm`, because the desktop app takes everything in `src/` along and has no use for it. The server looks for a file in both folders, and `--pages` or `GOOSE_PAGES` names others, written like a `PATH`. The build brings its own wasm-bindgen, in the version from `Cargo.lock`. `src/web.js` tells her about the pointer, the clock and the settings and does what she asks for. `src/speaker.js` plays her sounds, and `src/socket.js` talks to the agent.

On somebody else's page `src/overlay.js` puts her into a frame, so a page at another address can't read the password or what she writes. The frame only takes the pointer over her boxes. A page doesn't notice the pointer while it is over one of its own frames, so an invisible element cut to the same boxes lies under hers and catches it there.

## How she knows your appointments

`crates/brain/src/calendar.rs` reads calendars, by CalDAV or from a private .ics link, and `crates/core/src/reminders.rs` looks every few seconds whether something is due. Google, Outlook and Proton hand out such a link in their settings, so nobody has to register an app or sign in through the goose. She only ever reads.

## How she brings you news

`crates/brain/src/feed.rs` reads RSS, Atom and JSON feeds every five minutes, and `crates/core/src/news.rs` remembers which entries she has told you about. What is in a feed when you add it stays unsaid. An entry that leaves the feed before she got to it does too, so a feed can also list what is waiting right now, such as failed backups. A click on Open shows the link of the entry in the browser.

A feed can ask to be read more often with `Cache-Control: max-age`, down to every fifteen seconds. An Atom entry can also be a letter, which opens in her bubble and goes back once it was read:

```xml
<entry>
  <id>urn:answers:42</id>
  <title>Two answers</title>
  <link rel="goose:reply" href="https://board.example.com/answers/42"/>
  <content type="text"># Is the backup done?

Yes, at four in the morning.</content>
</entry>
```

A blank line starts a new paragraph, and a line that starts with `# ` is a heading. When the user presses Read, she posts `{"note": ""}` to the address, or whatever the user wrote into the field below. A letter whose entry leaves the feed closes by itself. She only posts when the address has the same origin as the feed.

## On a server

`npm run server` starts the agent on the server, once per task. One line puts the goose over any other page, and clicks beside her still reach that page:

```html
<script src="http://localhost:5173/overlay.js"></script>
```

| Variable | Meaning |
| --- | --- |
| `GOOSE_SITES` | Pages that may show the goose, such as `https://dash.example.com`. Browsers refuse all others. |
| `GOOSE_URL` | The one address the agent answers. Without it a goose with a password answers under every address she is opened at, and one without only on `http://localhost:5173/`. A reverse proxy that does not pass the `Host` header on needs it. |
| `GOOSE_PASSWORD` | The goose asks for it once per tab before she takes a task. The server needs one to listen anywhere but on `localhost`. |
| `HOST`, `PORT` | Where the server listens, `localhost` and `5173` by default |
| `GOOSE_DATA` | The folder for `goose-keys.json`, by default the one the server was started from |

Before each task the agent gets a short description of the machine it runs on (system, disks, installed tools, and whether it sits in a container). The desktop app does the same for the computer it runs on. In a container the agent sees only the container. Mount `/var/run/docker.sock` to let it manage the host's containers, or run the server on the host itself to let it work there.

Whoever knows the password can give the agent tasks and approve them. Put HTTPS in front before it leaves your own machine, or the password travels in the clear.

`compose.yaml` runs the same server in a container. It brings no agent along. What `npm install -g` puts into the container lands in its `/config` volume, together with the agents' sign-in, the keys and `goose-work`.

## Packages

`.github/workflows/build.yml` runs the tests on Windows, macOS and Linux on every push. It also builds the installers, the Linux packages and the server image, starts each of them once and keeps the files as artifacts. A tag `v*` runs `release.yml`, which puts them on the release. The tag needs its notes in `.github/release-notes/`, its version in `package.json` and a release entry in the Flatpak's metainfo.

`npx tauri build` makes the packages for macOS and Linux. `node scripts/knightsight.mjs` fetches the KnightSight they bring along, and `--config` with the files in `crates/desktop/macos` and `crates/desktop/linux` puts it in. On Windows `crates/sight` uses KnightSight's own crates instead. The Windows installer is [PommelPorter](https://github.com/junkerderprovinz/pommelporter), set up in `installer/`, and needs Go:

```
npm run build
node scripts/installer.mjs installer.exe
```

Both refuse while `src/sounds/own/` exists, because everything in `src/` goes into the app.

The programs for Linux need the headers of GTK, WebKitGTK, D-Bus and ALSA. The workflow names the packages.

On Linux the app has to run on X11 or XWayland, because Wayland neither lets it place its window nor tells it where the pointer is. The app and its packages set `GDK_BACKEND` for that.

## Updates

`crates/desktop/src/desk/update.rs` asks GitHub for the latest release once a day, checks the file against `checksums.txt` and puts it in place for the next start. That works for the portable program on Windows, the AppImage and the app on macOS. The copy PommelPorter installs is replaced by its scheduled task, which starts the program with `--update`, or by an administrator through **Update now**. A deb, a Flatpak and the container only say that something newer is out.

The installer quits a running goose through the two windows in `crates/desktop/src/desk/installer.rs` and sets the start with the computer with `--autostart on` or `off`.

## What she does

Left alone, the goose pulls in notes and memes backwards from beyond the screen edge, peeks in from outside, pecks, lays eggs, leaves muddy footprints, steals the mouse pointer, shoves windows and fetches a stick. Each of these has a switch and a button to try it in the settings. She also loses feathers, naps, brings her goslings, watches her relatives fly past, walks on the ceiling, draws with a crayon, takes photos and asks questions whose No button runs away. Sir Booh shouts, spins, brings memes, peeks, turns off the lights, vanishes, writes on fogged glass, giggles behind the pointer and takes photos he never shows up on. The two visit each other. Every allowed prank comes up once before any of them repeats.

A right click on the helper, or on its icon beside the clock, opens a menu to send it for a note or a meme, tidy up everything lying around, take out a toy, switch the mode and open the settings. A left click on the icon asks for a new task, except on a Mac, where it opens the menu. The helper is chosen in the settings, and so is the mode. Quiet clears away what lies around and keeps the helper in its corner. Put it down somewhere else in that mode and it stays there, also after a restart, until it is put back near the corner. Normal lets it wander, and on steroids the goose charges at the mouse pointer with a knife in its beak. When she pushes the screen crooked on Windows, she tilts a picture of it, which stays in the program's memory and is gone once the screen is straight. Sir Booh on steroids turns off the light for a secret party with a disco ball. Turn it back on and he plays innocent, only to sneak back to the switch two or three times before he gives up.

## Settings

The settings window lives in `settings/` and is built with Vue and the GlimStone components into `src/settings/` (`npm run settings`, which the other scripts run first). `src/store.js` keeps the values in localStorage and tells the other pages about every change. On the desktop `src/link.js` passes them on to the program, which keeps them in `settings.json`.

The bubble with the text field, the right-click menu and the choice of a helper are Vue components in `ui/`. `npm run ui` builds them into `src/ui/ui.js`, which exports a mount function for each. They draw what they are given and report every click. Only the size somebody pulled the bubble to comes from the settings. That way `test/ui.test.mjs` tries them without a goose.

She speaks the 42 languages of GlimStone. Each one is a file in `src/words` for what she says and one in `settings/words` for the settings. A new one also goes into `SPOKEN` in `src/store.js` and into `crates/desktop/src/words.rs`, and `npm test` names every text it still lacks. The version on the info page comes from `package.json`.

The goose and Sir Booh each have their own pile of memes. In the browser, pictures added to one stay in an IndexedDB and own honks in localStorage. The desktop app keeps copies of both as files beside its settings.

The logos in `settings/marks.json` come from [LobeHub Icons](https://github.com/lobehub/lobe-icons) (MIT), [Simple Icons](https://github.com/simple-icons/simple-icons) (CC0) and [Dashboard Icons](https://github.com/homarr-labs/dashboard-icons) (Apache 2.0), the others from GlimStone. The brands belong to their owners. The graffiti is written in [Sedgwick Ave Display](https://github.com/googlefonts/sedgwickave) (OFL 1.1, licence in `src/fonts/OFL.txt`).

## Sounds

The goose's honks are the ones from [Desktop Goose](https://samperson.itch.io/desktop-goose) by samperson, who sampled them from [Untitled Goose Game](https://goose.game/) by House House. They are not covered by the licence of this repository. Small noises such as splashes and kicks are synthesized in `src/speaker.js` and `crates/desktop/src/sound/noise.rs`, and `snore`, `snore-raccoon`, `cups`, `brushes`, `done-chime`, `clang-1` to `clang-4`, `crash`, `drum` and `slurp` are generated the same way. `paw-1` to `paw-4`, `drag-bin`, `drag-safe`, `drag-window`, `drag-paper`, `glass`, `cage`, `lid`, `tilt` and `rattle` are built from the CC0 packs [Impact Sounds](https://kenney.nl/assets/impact-sounds) and [RPG Audio](https://kenney.nl/assets/rpg-audio) by Kenney. `march` is the main theme of Preußens Gloria by J. G. Piefke (1871), played by the Heeresmusikkorps Koblenz at Ehrenbreitstein Fortress in 2011, cut from a [video by Holger Weinandt](https://commons.wikimedia.org/wiki/File:Video_Heeresmusikkorps_Preu%C3%9Fentag_Festung_Ehrenbreitstein_Koblenz_2011.webm) under [CC BY-SA 3.0 DE](https://creativecommons.org/licenses/by-sa/3.0/de/deed.en). `polka` is the Tiroler Polka in the remix by Kloß mit Soß, used with permission and not covered by the licence of this repository. The other files in `src/sounds/` are cut from CC0 recordings on Freesound, and Sir Booh's are pitched to one voice:

| File | Sound |
| --- | --- |
| `step-1` to `step-4` | [803193](https://freesound.org/s/803193/) |
| `knife` | [107589](https://freesound.org/s/107589/) |
| `hiss` | [581157](https://freesound.org/s/581157/) |
| `wings` | [389634](https://freesound.org/s/389634/) |
| `peck` | [816237](https://freesound.org/s/816237/) |
| `paper` | [211246](https://freesound.org/s/211246/) |
| `egg` | [245646](https://freesound.org/s/245646/) |
| `mud` | [445109](https://freesound.org/s/445109/) |
| `gust`, `wind` | [250138](https://freesound.org/s/250138/) |
| `horn` | [437687](https://freesound.org/s/437687/) |
| `ask` | [401542](https://freesound.org/s/401542/) |
| `done-kalimba` | [625192](https://freesound.org/s/625192/) |
| `done-wood` | [692828](https://freesound.org/s/692828/) |
| `done-drop` | [792927](https://freesound.org/s/792927/) |
| `done-bowl` | [841989](https://freesound.org/s/841989/) |
| `done-tada` | [397355](https://freesound.org/s/397355/) |
| `crayon` | [377124](https://freesound.org/s/377124/) |
| `knock`, `tap` | [630495](https://freesound.org/s/630495/) |
| `crack` | [575211](https://freesound.org/s/575211/), [168712](https://freesound.org/s/168712/), [576448](https://freesound.org/s/576448/) |
| `duck` | [685067](https://freesound.org/s/685067/) |
| `typing` | [138049](https://freesound.org/s/138049/) |
| `inhale` | [608216](https://freesound.org/s/608216/) |
| `spray` | [707374](https://freesound.org/s/707374/) |
| `squeak` | [443241](https://freesound.org/s/443241/) |
| `moan`, `hoo-1` to `hoo-3` | [541635](https://freesound.org/s/541635/) |
| `whoosh` | [715784](https://freesound.org/s/715784/) |
| `cackle` | [202096](https://freesound.org/s/202096/) |
| `giggle` | [535257](https://freesound.org/s/535257/) |
| `boo-1` to `boo-4`, `bigboo` | [187108](https://freesound.org/s/187108/) |
| `fail` | [175409](https://freesound.org/s/175409/) |
| `flock` | [425488](https://freesound.org/s/425488/) |
| `snap` | [691909](https://freesound.org/s/691909/) |
| `chitter-1` to `chitter-4`, `chirp-1` to `chirp-3` | [637445](https://freesound.org/s/637445/) |
| `wash` | [185057](https://freesound.org/s/185057/) |
