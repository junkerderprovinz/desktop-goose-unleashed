import { useEffect, useRef, useState, useSyncExternalStore } from 'react';
import { componentText, copyText, darkShowing, oledRefusal, watchArmed, watchDarkShowing } from '@glimstone/core';
import { APPLE_SVG, DOCKER_SVG, FLATPAK_SVG, LINUX_SVG, TRUENAS_SVG, UNRAID_SVG, WINDOWS_SVG, ZIP_SVG } from '@glimstone/core/appMarks';
import { AccentChoice } from '@glimstone/react/AccentChoice';
import { Button } from '@glimstone/react/Button';
import { Card } from '@glimstone/react/Card';
import { FieldRow } from '@glimstone/react/FieldRow';
import { FieldRowGroup } from '@glimstone/react/FieldRowGroup';
import { IconButton } from '@glimstone/react/IconButton';
import { LanguagePicker } from '@glimstone/react/LanguagePicker';
import { Notice } from '@glimstone/react/Notice';
import { BrandMark, ReadmeButton } from '@glimstone/react/ReadmeButton';
import { Selector } from '@glimstone/react/Selector';
import { SettingsNav } from '@glimstone/react/SettingsNav';
import { Slider } from '@glimstone/react/Slider';
import { TextField } from '@glimstone/react/TextField';
import { TimePicker, TimeRangePicker } from '@glimstone/react/TimePicker';
import { Toggle } from '@glimstone/react/Toggle';
import { ToneChoice } from '@glimstone/react/ToneChoice';
import { agent } from '../src/agent.js';
import { Problem } from '../src/brain/problem.js';
import { NAMES, PRANKS_OF, WILD_OF, addMemes, change, clearMemes, language, nameOf, onChange, ownHonks, ownMemes, poke, setMode, setOwnHonks, settings, spoken } from '../src/store.js';
import { BRAINS, CALENDARS, ConnectionsCard, TOOLS } from './Connections.jsx';
import { Glyph } from './Glyph.jsx';
import { InfoPage } from './Info.jsx';
import { t } from './text.js';
import { REPO, VERSION, desktop, openUrl } from './updates.js';

const words = () => componentText(spoken());
const useSettings = () => useSyncExternalStore(onChange, () => settings);
const assets = new URL('..', import.meta.url).href;

const Switch = ({ name }) => <Toggle checked={useSettings()[name]} onChange={(on) => change({ [name]: on })} />;
const picks = (map, glyphs = {}) => Object.entries(map).map(([id, label]) => ({ id, label, glyph: glyphs[id] && <Glyph name={glyphs[id]} /> }));

// Column and row in the sprite sheet of the overlay.
const POSES = { idle: [0, 2], blink: [1, 2], honk: [2, 2], carry: [0, 1], knife: [2, 3] };

function Art({ helper, pose }) {
  if (helper === 'booh') {
    const file = pose === 'idle' || pose === 'blink' ? 'idle' : 'wave';
    return <img className={pose === 'knife' ? 'ghost-art big' : 'ghost-art'} src={`${assets}booh/${file}.webp`} alt="" />;
  }
  const [col, row] = POSES[pose];
  return <span className="pose" style={{ backgroundImage: `url(${assets}goose.webp)`, backgroundPosition: `${-col * 92}px ${-row * 100}px` }} />;
}

// Tiles with a picture of which one is chosen; the arrow keys move the choice.
function Tiles({ label, className, value, onPick, tiles }) {
  const step = (e, at) => {
    const by = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    if (!by) return;
    e.preventDefault();
    const next = (at + by + tiles.length) % tiles.length;
    onPick(tiles[next].id);
    e.currentTarget.parentElement.children[next].focus();
  };
  return (
    <div role="radiogroup" aria-label={label} className={className}>
      {tiles.map(({ id, title, sub, art }, at) => (
        <button
          key={id}
          type="button"
          role="radio"
          aria-checked={id === value}
          tabIndex={id === value || (!value && at === 0) ? 0 : -1}
          className="glim-choice glim-choice--stacked tile"
          onClick={() => onPick(id)}
          onKeyDown={(e) => step(e, at)}
        >
          <span className="art">{art}</span>
          <span>
            <span className="glim-choice-title">{title}</span>
            <span className="glim-choice-sub">{sub}</span>
          </span>
        </button>
      ))}
    </div>
  );
}

function GeneralPage() {
  const s = useSettings();
  const pose = { quiet: 'blink', normal: 'carry', steroids: 'knife' };
  return (
    <>
      <Card title={t().mode}>
        <Tiles
          label={t().mode}
          className="modes"
          value={s.mode}
          onPick={setMode}
          tiles={Object.entries(s.helper === 'booh' ? t().modesBooh : t().modes).map(([id, [title, sub]]) => ({ id, title, sub, art: <Art helper={s.helper} pose={pose[id]} /> }))}
        />
      </Card>
      <Card title={t().helper}>
        <Tiles
          label={t().helper}
          className="helpers"
          value={s.helper}
          onPick={(helper) => change({ helper })}
          tiles={['goose', 'booh'].map((id) => ({ id, title: nameOf(id), sub: t()[`${id}Sub`], art: <Art helper={id} pose="idle" /> }))}
        />
        <FieldRow label={t().name} hint={t().nameHint}>
          <TextField value={s.names[s.helper ?? 'goose']} placeholder={NAMES[s.helper ?? 'goose']} maxLength={24} onChange={(e) => change({ names: { ...s.names, [s.helper ?? 'goose']: e.target.value } })} />
        </FieldRow>
      </Card>
      {desktop && (
        <Card title={t().start}>
          <FieldRowGroup>
            <FieldRow label={t().autostart} hint={t().autostartHint}><Switch name="autostart" /></FieldRow>
            <FieldRow label={t().fullscreen} hint={t().fullscreenHint}><Switch name="fullscreen" /></FieldRow>
          </FieldRowGroup>
        </Card>
      )}
    </>
  );
}

function Prank({ id, text = id }) {
  const { pranks } = useSettings();
  const [label, hint] = t().prank[text];
  return (
    <FieldRow label={label} hint={hint}>
      {id !== 'chase' && <IconButton tip={t().show} glyph={<Glyph name="SendTest" />} onClick={() => poke(`prank:${id}`)} />}
      <Toggle checked={pranks[id]} onChange={(on) => change({ pranks: { ...pranks, [id]: on } })} />
    </FieldRow>
  );
}

function MemeRow({ helper }) {
  const [count, setCount] = useState(0);
  const input = useRef(null);
  const recount = async () => setCount((await ownMemes(helper)).length);
  useEffect(() => void recount(), [helper]);
  return (
    <FieldRow label={t().ownMemes[helper]} hint={t().ownMemesHint[helper]}>
      {count > 0 && <Button label={t().clearMemes.replace('{count}', count)} labelKey={null} onClick={() => clearMemes(helper).then(recount)} />}
      <Button label={t().addMemes} labelKey="Upload" onClick={() => input.current.click()} />
      <input ref={input} type="file" accept="image/*" multiple hidden onChange={(e) => addMemes(helper, [...e.target.files]).then(recount)} />
    </FieldRow>
  );
}

function PranksPage() {
  const s = useSettings();
  const goose = s.helper !== 'booh';
  return (
    <>
      <Card title={t().pranks}>
        {s.mode === 'quiet' && (
          <Notice tone="neutral" action={<Button label={t().quietAction} labelKey={null} onClick={() => setMode('normal')} />}>
            {t().quietNotice}
          </Notice>
        )}
        <FieldRowGroup>
          <FieldRow label={t().rate} hint={t().rateHint}>
            <Selector inline activation="manual" items={picks(t().rates)} value={s.rate} onChange={(rate) => change({ rate })} />
          </FieldRow>
          <Prank id="chase" />
          {PRANKS_OF[goose ? 'goose' : 'booh'].filter((id) => id !== 'meme').map((id) => (
            <Prank key={id} id={id} text={id === 'peck' && !goose ? 'twirl' : id} />
          ))}
          <Prank id="meme" />
          <MemeRow helper={goose ? 'goose' : 'booh'} />
        </FieldRowGroup>
      </Card>
      <Card title={t().wildPranks}>
        <FieldRowGroup>
          {WILD_OF[goose ? 'goose' : 'booh'].map((id) => (
            <Prank key={id} id={id} />
          ))}
        </FieldRowGroup>
      </Card>
      <Card title={t().extras}>
        <FieldRowGroup>
          <FieldRow label={t().hat} hint={t().hatHint}>
            <Selector inline activation="manual" items={picks(t().hats)} value={s.hats[s.helper ?? 'goose']} onChange={(hat) => change({ hats: { ...s.hats, [s.helper ?? 'goose']: hat } })} />
          </FieldRow>
          <FieldRow label={t().specialDays} hint={t().specialDaysHint}><Switch name="specialDays" /></FieldRow>
          <FieldRow label={t().steps} hint={t().stepsHint}><Switch name="steps" /></FieldRow>
          <FieldRow label={t().sleepy} hint={t().sleepyHint}><Switch name="sleepy" /></FieldRow>
        </FieldRowGroup>
      </Card>
    </>
  );
}

const dataUrl = (file) =>
  new Promise((resolve) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result);
    reader.readAsDataURL(file);
  });

// Honks of the user's own, for anybody who has better ones lying around.
function HonkRow() {
  const [own, setOwn] = useState(ownHonks().length);
  const [refused, setRefused] = useState(false);
  const input = useRef(null);
  const take = async (files) => {
    const fits = files.every((f) => f.type.startsWith('audio/')) && files.reduce((sum, f) => sum + f.size, 0) <= 1024 * 1024;
    setRefused(!fits);
    if (!fits) return;
    setOwnHonks(await Promise.all(files.map(dataUrl)));
    setOwn(files.length);
    poke('honk');
  };
  const drop = () => {
    setOwnHonks([]);
    setOwn(0);
  };
  return (
    <FieldRow label={t().ownHonk} hint={t().ownHonkHint}>
      {own > 0 && <Button label={t().dropHonk} labelKey={null} onClick={drop} />}
      <Button label={refused ? t().badHonk : t().chooseHonk} labelKey="Upload" tone={refused ? 'warn' : undefined} onClick={() => input.current.click()} />
      <input ref={input} type="file" accept="audio/*" multiple hidden onChange={(e) => e.target.files.length && take([...e.target.files])} />
    </FieldRow>
  );
}

function SoundPage() {
  const s = useSettings();
  return (
    <Card title={t().sound}>
      <FieldRowGroup>
        <FieldRow label={t().soundOn}><Switch name="sound" /></FieldRow>
        {s.sound && (
          <>
            <FieldRow label={t().volume}>
              <Slider value={s.volume} min={0} max={100} step={5} format={(v) => `${v} %`} onChange={(volume) => change({ volume })} />
            </FieldRow>
            {s.helper !== 'booh' && <HonkRow />}
            <FieldRow label={t().night} hint={t().nightHint}>
              {s.night && <TimeRangePicker value={s.nightHours} minuteStep={15} text={words().timePicker} onChange={(nightHours) => change({ nightHours })} />}
              <Switch name="night" />
            </FieldRow>
          </>
        )}
      </FieldRowGroup>
    </Card>
  );
}

// Letting her off the leash takes a second press, like everything that cannot be undone. The
// question stands on a button of its own, because a narrow window folds the choices into a list.
function AskRow() {
  const { ask } = useSettings();
  const [armed, setArmed] = useState(false);
  const question = useRef(null);
  useEffect(() => {
    if (armed) return watchArmed(question.current, () => setArmed(false));
  }, [armed]);
  const choose = (next) => {
    setArmed(next === 'never' && ask !== 'never');
    if (next !== 'never') change({ ask: next });
  };
  const free = () => {
    setArmed(false);
    change({ ask: 'never' });
  };
  return (
    <FieldRow label={t().ask} hint={ask === 'never' ? t().neverHint : t().askHint}>
      {armed && <span ref={question}><Button label={t().reallyNever} labelKey={null} tone="accent" onClick={free} /></span>}
      <Selector inline activation="manual" items={picks(t().asks)} value={ask} onChange={choose} />
    </FieldRow>
  );
}

function BrainPage() {
  const s = useSettings();
  const brains = (list) => change({ brains: list, brain: list.some((b) => b.id === s.brain) ? s.brain : list[0]?.id });
  return (
    <>
      <ConnectionsCard
        title={t().brain}
        hint={t().brainHint}
        kinds={BRAINS}
        wording={t().brainWindow}
        empty={t().noBrain}
        art="brain"
        list={s.brains}
        onChange={brains}
        active={s.brain}
        onUse={(brain) => change({ brain })}
        onTest={async (brain) => (await agent.greet(brain)) || t().someoneHome}
      />
      <ConnectionsCard
        title={t().tools}
        hint={t().toolsHint}
        kinds={TOOLS}
        wording={t().toolWindow}
        empty={t().noTools}
        art="tools"
        list={s.tools}
        onChange={(tools) => change({ tools })}
        onTest={async (tool) => t().toolsFound.replace('{n}', (await agent.knock(tool)).length)}
      />
      <Card title={t().leash}>
        <FieldRowGroup>
          <AskRow />
          <FieldRow label={t().folder} hint={t().folderHint}>
            <TextField mono value={s.folder} onChange={(e) => change({ folder: e.target.value })} />
          </FieldRow>
        </FieldRowGroup>
      </Card>
    </>
  );
}

async function countEvents(calendar) {
  const now = Date.now();
  const { events, troubles } = await agent.agenda([calendar], now, now + 7 * 24 * 60 * 60_000);
  if (troubles.length) throw new Problem(troubles[0].problem, troubles[0].params);
  return t().eventsFound.replace('{n}', events.length);
}

function CalendarPage() {
  const s = useSettings();
  return (
    <>
      <ConnectionsCard
        title={t().calendars}
        kinds={CALENDARS}
        wording={t().calendarWindow}
        empty={t().noCalendars}
        art="calendar"
        list={s.calendars}
        onChange={(calendars) => change({ calendars })}
        onTest={countEvents}
      />
      <Card title={t().remind}>
        <FieldRowGroup>
          <FieldRow label={t().lead}>
            <Selector inline activation="manual" items={[5, 10, 15, 30].map((m) => ({ id: m, label: String(m) }))} value={s.lead} onChange={(lead) => change({ lead })} />
          </FieldRow>
          <FieldRow label={t().stubborn} hint={t().stubbornHint}><Switch name="stubborn" /></FieldRow>
          <FieldRow label={t().digest} hint={t().digestHint}>
            {s.digest && <TimePicker value={s.digestAt} minuteStep={15} text={words().timePicker} onChange={(digestAt) => change({ digestAt })} />}
            <Switch name="digest" />
          </FieldRow>
        </FieldRowGroup>
        <div className="foot">
          <Button label={t().tryIt} labelKey="Notifications" onClick={() => poke('remind')} />
        </div>
      </Card>
      <Card title={t().useful} hint={t().usefulHint}>
        <FieldRowGroup>
          <FieldRow label={t().water} hint={t().waterHint}><Switch name="water" /></FieldRow>
          <FieldRow label={t().breaks} hint={t().breaksHint}><Switch name="breaks" /></FieldRow>
          <FieldRow label={t().home} hint={t().homeHint}>
            {s.home && <TimePicker value={s.homeAt} minuteStep={15} text={words().timePicker} onChange={(homeAt) => change({ homeAt })} />}
            <Switch name="home" />
          </FieldRow>
        </FieldRowGroup>
      </Card>
    </>
  );
}

function LookPage() {
  const s = useSettings();
  useSyncExternalStore(watchDarkShowing, darkShowing);
  const { dark, light, system } = t().themes;
  return (
    <>
      <Card title={t().display}>
        {language() !== spoken() && <Notice>{t().learning}</Notice>}
        <FieldRowGroup>
          <FieldRow label={t().language}>
            <LanguagePicker value={language()} onChange={(next) => change({ language: next })} width="hug" />
          </FieldRow>
          <FieldRow label={t().theme}>
            <Selector inline activation="manual" items={picks(t().themes, { dark: 'Moon', light: 'Sun', system: 'ThemeSystem' })} value={s.theme} onChange={(theme) => change({ theme })} />
          </FieldRow>
          <FieldRow label={t().oled} hint={t().oledHint}>
            <Toggle checked={s.oled} refused={oledRefusal(s.theme, { sentence: t().oledLight, dark, light, system })} onChange={(oled) => change({ oled })} />
          </FieldRow>
          <FieldRow label={words().tone.strength}>
            <Selector
              inline
              activation="manual"
              items={picks({ neutral: words().tone.neutral, soft: words().tone.soft, strong: words().tone.strong }, { neutral: 'ToneNeutral', soft: 'ToneSoft', strong: 'ToneStrong' })}
              value={s.toneStrength}
              onChange={(toneStrength) => change({ toneStrength })}
            />
          </FieldRow>
          <FieldRow label={t().shape}>
            <Selector inline activation="manual" items={picks(t().shapes, { round: 'CornerRound', soft: 'CornerSoft', square: 'CornerSquare' })} value={s.shape} onChange={(shape) => change({ shape })} />
          </FieldRow>
        </FieldRowGroup>
      </Card>
      <Card title={t().colours}>
        <FieldRowGroup>
          <FieldRow label={t().accent}>
            <AccentChoice label={t().accent} value={s.accent || undefined} text={words().accentChoice} onChange={(accent) => change({ accent: accent ?? '' })} />
          </FieldRow>
          <FieldRow label={words().tone.label} hint={words().tone.hint}>
            <ToneChoice label={words().tone.label} value={s.tone || undefined} text={words().toneChoice} onChange={(tone) => change({ tone: tone ?? '' })} />
          </FieldRow>
        </FieldRowGroup>
      </Card>
    </>
  );
}

const FILES = `${REPO}/releases/latest/download/desktop-goose-unleashed-`;
const DOCKER_RUN = 'docker run -d --name desktop-goose-unleashed -p 5173:5173 -v /path/to/appdata:/config -e GOOSE_PASSWORD=change-me junkerderprovinz/desktop-goose-unleashed:latest';

// A link in the desktop app would replace the settings with the page it leads to.
const follow = (e) => {
  if (!desktop) return;
  e.preventDefault();
  openUrl(e.currentTarget.href);
};

const Build = ({ svg, ...props }) => <ReadmeButton mark={<BrandMark svg={svg} />} markClass={`glim-${props.brand}-mark`} soonLabel={t().soon} onLinkClick={follow} {...props} />;

function PerChip({ brand, name, svg, x64, arm }) {
  return (
    <Build
      brand={brand}
      svg={svg}
      parts={[
        { name, sub: 'x64', href: FILES + x64 },
        { name: 'ARM64', label: `${name} ARM64`, href: FILES + arm },
      ]}
    />
  );
}

function DockerBuild() {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    setCopied(await copyText(DOCKER_RUN));
    setTimeout(setCopied, 1800, false);
  };
  return <Build brand="docker" svg={DOCKER_SVG} parts={[{ name: 'Docker', sub: copied ? t().copied : t().copyCommand, onClick: copy }]} hint={`${t().dockerHint} ${DOCKER_RUN}`} note={copied} />;
}

// Shows the form of the app this one is not.
function AppPage() {
  if (desktop) {
    return (
      <Card title={t().serverApp} hint={t().serverAppHint}>
        <div className="glim-readme-btn-rows">
          <Build brand="unraid" svg={UNRAID_SVG} parts={[{ name: 'Unraid' }]} />
          <Build brand="truenas" svg={TRUENAS_SVG} parts={[{ name: 'TrueNAS' }]} />
          <DockerBuild />
          <Build brand="zip" svg={ZIP_SVG} parts={[{ name: t().source, sub: 'ZIP', href: `${REPO}/archive/refs/tags/v${VERSION}.zip` }]} />
        </div>
      </Card>
    );
  }
  return (
    <Card title={t().desktopApp} hint={t().desktopAppHint}>
      <div className="glim-readme-btn-rows">
        <PerChip brand="windows" name="Windows" svg={WINDOWS_SVG} x64="windows-amd64-installer.exe" arm="windows-arm64-installer.exe" />
        <Build brand="apple" svg={APPLE_SVG} parts={[{ name: 'macOS', sub: 'Apple & Intel', href: `${FILES}macos-universal.dmg` }]} />
        <PerChip brand="linux" name="AppImage" svg={LINUX_SVG} x64="linux-amd64.AppImage" arm="linux-arm64.AppImage" />
        <PerChip brand="linux" name="Debian" svg={LINUX_SVG} x64="linux-amd64.deb" arm="linux-arm64.deb" />
        <PerChip brand="flatpak" name="Flatpak" svg={FLATPAK_SVG} x64="linux-amd64.flatpak" arm="linux-arm64.flatpak" />
      </div>
    </Card>
  );
}

const PAGES = { general: GeneralPage, look: LookPage, pranks: PranksPage, sound: SoundPage, brain: BrainPage, calendar: CalendarPage, app: AppPage, info: InfoPage };
const GROUPS = {
  basics: { general: 'TabGeneral', look: 'TabLook' },
  pest: { pranks: 'MotionWild', sound: 'FileAudio' },
  work: { brain: 'Compute', calendar: 'Calendar' },
  rest: { app: 'TabApp', info: 'TabInfo' },
};
let lastPage = 'general';

export function Settings() {
  const [page, setPage] = useState(lastPage);
  const open = (id) => {
    if (id) lastPage = id;
    setPage(id);
  };
  const Page = PAGES[page];
  return (
    <SettingsNav
      label={t().title}
      value={page}
      onChange={open}
      groups={Object.entries(GROUPS).map(([id, pages]) => ({
        title: t().groups[id],
        items: Object.entries(pages).map(([p, glyph]) => ({ id: p, label: t().pages[p], glyph: <Glyph name={glyph} /> })),
      }))}
    >
      <div className="pages">{Page && <Page />}</div>
    </SettingsNav>
  );
}
