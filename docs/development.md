# Development

How the goose works inside, how to run her from the source and where her sounds come from.

## Run it

- Browser, with a scripted demo agent: `npm install`, `npm run web`, then open http://localhost:5173/
- Browser, with a real agent on the same machine: `npm run server`
- Desktop: `npm install`, then `npm run dev`, or `npm run build` for the program in `src-tauri/target/release`

`npm test` runs the agent code against stand-ins for an agent, a model, a tool server and a calendar server.

## How she talks to agents

`src/brain/` holds everything that talks to an agent, and `catalog.js` lists them. The desktop app runs it in the page, with `src/host.js` and `src-tauri/src/host.rs` doing what a page cannot. The server runs the same code in Node, with `web/host.mjs`.

- `claude.js` speaks stream-json with Claude Code. A hook makes it ask before every tool call.
- `acp.js` speaks the [Agent Client Protocol](https://agentclientprotocol.com) with all other command line agents. The protocol leaves it to the agent when to ask, so the catalog names the strictest mode of each one, and she refuses an agent that will not enter it.
- `chat.js` gives models behind an OpenAI-compatible API four tools (list, read, write, run) and whatever is in the toolbox.

Keys go into the keyring of the system, on a server into `goose-keys.json`. Files land in `goose-work` in your home folder, on a server in the folder it was started from.

## How she knows your appointments

`src/calendar.js` reads calendars, by CalDAV or from a private .ics link, and `src/clock.js` looks every few seconds whether something is due. Google, Outlook and Proton hand out such a link in their settings, so nobody has to register an app or sign in through the goose. She only ever reads.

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

`.github/workflows/build.yml` builds the installers, the Linux packages and the server image on every push, starts each of them once and keeps the files as artifacts. A tag `v*` runs `release.yml`, which puts them on the release. The tag needs its notes in `.github/release-notes/`, its version in `package.json` and a release entry in the Flatpak's metainfo.

`npx tauri build` makes the packages for macOS and Linux. The Windows installer is [PommelPorter](https://github.com/junkerderprovinz/pommelporter), set up in `installer/`, and needs Go:

```
npm run build
node scripts/installer.mjs installer.exe
```

Both refuse while `src/sounds/own/` exists, because everything in `src/` goes into the app.

On Linux the app has to run on X11 or XWayland, because Wayland neither lets it place its window nor tells it where the pointer is. The app and its packages set `GDK_BACKEND` for that.

## Updates

`src-tauri/src/update.rs` asks GitHub for the latest release once a day, checks the file against `checksums.txt` and puts it in place for the next start. That works for the portable program on Windows, the AppImage and the app on macOS. The copy PommelPorter installs is replaced by its scheduled task, which starts the program with `--update`, or by an administrator through **Update now**. A deb, a Flatpak and the container only say that something newer is out.

The installer quits a running goose through the two windows in `src-tauri/src/installer.rs` and sets the start with the computer with `--autostart on` or `off`.

## What she does

Left alone, the goose pulls in notes and memes backwards from beyond the screen edge, peeks in from outside, pecks, lays eggs, leaves muddy footprints, steals the mouse pointer, shoves windows and fetches a stick. Each of these has a switch and a button to try it in the settings. She also loses feathers, naps, brings her goslings, watches her relatives fly past, walks on the ceiling, draws with a crayon, takes photos and asks questions whose No button runs away. Sir Booh shouts, spins, brings memes, peeks, turns off the lights, vanishes, writes on fogged glass, giggles behind the pointer and takes photos he never shows up on. The two visit each other. Every allowed prank comes up once before any of them repeats.

A right click on the helper opens a menu to send it for a note or a meme, tidy up everything lying around and open the settings. The helper and its mode are chosen there. Quiet keeps the helper in its corner, normal lets it wander, and on steroids the goose charges at the mouse pointer with a knife in its beak. When she pushes the screen crooked on Windows, she tilts a picture of it, which stays in the program's memory and is gone once the screen is straight. Sir Booh on steroids turns off the light for a secret party with a disco ball. Turn it back on and he plays innocent, only to sneak back to the switch two or three times before he gives up.

## Settings

The settings window lives in `settings/` and is built from the GlimStone components into `src/settings/` (`npm run settings`, which the other scripts run first). `src/store.js` keeps the values in localStorage and tells the overlay about every change.

She speaks the 42 languages of GlimStone. Each one is a file in `src/words` for what she says and one in `settings/words` for the settings. A new one also goes into `SPOKEN` in `src/store.js`, and `npm test` names every text it still lacks. The version on the info page comes from `package.json`.

The goose and Sir Booh each have their own pile of memes. Pictures added to one stay in an IndexedDB on the computer, and own honks stay in localStorage.

The logos in `settings/marks.json` come from [LobeHub Icons](https://github.com/lobehub/lobe-icons) (MIT), [Simple Icons](https://github.com/simple-icons/simple-icons) (CC0) and [Dashboard Icons](https://github.com/homarr-labs/dashboard-icons) (Apache 2.0), the others from GlimStone. The brands belong to their owners. The graffiti is written in [Sedgwick Ave Display](https://github.com/googlefonts/sedgwickave) (OFL 1.1, licence in `src/fonts/OFL.txt`).

## Sounds

The goose's honks are the ones from [Desktop Goose](https://samperson.itch.io/desktop-goose) by samperson, who sampled them from [Untitled Goose Game](https://goose.game/) by House House. They are not covered by the licence of this repository. Small noises such as splashes and kicks are synthesized in `src/sound.js`, and `snore` and `slide` are generated the same way. `march` is the main theme of Preußens Gloria by J. G. Piefke (1871), played by the Heeresmusikkorps Koblenz at Ehrenbreitstein Fortress in 2011, cut from a [video by Holger Weinandt](https://commons.wikimedia.org/wiki/File:Video_Heeresmusikkorps_Preu%C3%9Fentag_Festung_Ehrenbreitstein_Koblenz_2011.webm) under [CC BY-SA 3.0 DE](https://creativecommons.org/licenses/by-sa/3.0/de/deed.en). `polka` is the Tiroler Polka in the remix by Kloß mit Soß, used with permission and not covered by the licence of this repository. The other files in `src/sounds/` are cut from CC0 recordings on Freesound, and Sir Booh's are pitched to one voice:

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
| `done` | [397355](https://freesound.org/s/397355/) |
| `scrape` | [467472](https://freesound.org/s/467472/) |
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
