import { useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { componentText, copyText } from '@glimstone/core';
import { COFFEE_BUTTON_SVG } from '@glimstone/core/appMarks';
import { CRYPTO_MARKS } from '@glimstone/core/cryptoMarks';
import { CoffeeDialog } from '@glimstone/react/CoffeeDialog';
import { CryptoDonateDialog } from '@glimstone/react/CryptoDonateDialog';
import { InfoTile } from '@glimstone/react/InfoTile';
import { BrandMark } from '@glimstone/react/ReadmeButton';
import { spoken } from '../src/store.js';
import { Glyph } from './Glyph.jsx';
import { COFFEE, COINS, PAYPAL } from './giving.js';
import { t } from './text.js';
import { INSTALLER, REPO, VERSION, desktop, openUrl, useUpdates } from './updates.js';

const NAME = 'Desktop Goose Unleashed';
const words = () => componentText(spoken());

// Neither window brings its own way out by Escape, and both belong over the whole page.
function Giving({ of: Dialog, onClose, ...props }) {
  const card = useRef(null);
  useEffect(() => {
    const onKey = (e) => e.key === 'Escape' && onClose();
    document.addEventListener('keydown', onKey);
    card.current.focus();
    return () => document.removeEventListener('keydown', onKey);
  }, []);
  return createPortal(<Dialog ref={card} onClose={onClose} {...props} />, document.body);
}

function CryptoWindow({ onClose }) {
  const [[coin, network], pick] = useState([COINS[0], COINS[0].networks[0]]);
  const [copied, setCopied] = useState(false);
  const noted = (n) => ({ ...n, note: n.untagged && t().give.untagged });
  const dressed = ({ networks, ...rest }) => {
    const { tile, ink } = CRYPTO_MARKS[rest.id];
    return { ...rest, networks: networks.map(noted), tile: { color: tile, ink } };
  };
  return (
    <Giving
      of={CryptoDonateDialog}
      onClose={onClose}
      coins={COINS.map(dressed)}
      coin={dressed(coin)}
      network={noted(network)}
      onPick={({ id }, next) => {
        const found = COINS.find((c) => c.id === id);
        pick([found, found.networks.find((n) => n.id === next.id)]);
        setCopied(false);
      }}
      onCopy={async (_, { address }) => {
        setCopied(await copyText(address));
        setTimeout(setCopied, 1500, false);
      }}
      text={{ ...t().give.crypto, appeal: t().give.appeal, copyLabel: copied ? t().copied : t().copy, closeLabel: t().window.close }}
    />
  );
}

export function InfoPage() {
  const { able, auto, state, check, install, restart, setAuto } = useUpdates();
  const [giving, setGiving] = useState(null);
  const close = () => setGiving(null);
  const shown = state.version ?? VERSION;
  const { about, help, give } = t();
  return (
    <>
      <InfoTile
        version={{
          text: words().versionCard,
          name: NAME,
          version: VERSION,
          repoUrl: REPO,
          route: able ? 'install' : 'guide',
          state,
          onCheck: check,
          onUpdate: install,
          onRestart: restart,
          guideUrl: `${REPO}#updating`,
          onWhatsNew: () => openUrl(`${REPO}/releases/tag/v${shown}`),
          autoUpdate: able && auto,
          onAutoUpdateChange: setAuto,
          autoRefused: able ? undefined : t().cannotSelf[desktop ? 'packed' : 'server'],
          openUrl,
        }}
        components={{
          text: words().componentsCard,
          name: NAME,
          rows: [
            { name: 'ical.js', version: __ICAL__, repoUrl: 'https://github.com/kewisch/ical.js', kind: 'tool', hint: t().icalHint },
            ...(desktop && navigator.userAgent.includes('Windows')
              ? [{ name: 'PommelPorter', version: INSTALLER, repoUrl: 'https://github.com/junkerderprovinz/pommelporter', kind: 'installer', hint: words().componentsCard.installer }]
              : []),
          ],
          openUrl,
        }}
        help={{
          text: help,
          repoUrl: REPO,
          repoGlyph: <Glyph name="GitHub" />,
          discordUrl: 'https://discord.gg/XpMW5dgVRa',
          discordGlyph: <Glyph name="Discord" />,
          openUrl,
        }}
        about={{
          text: about,
          coffeeArt: <BrandMark svg={COFFEE_BUTTON_SVG} />,
          onCoffee: () => setGiving('coffee'),
          paypalGlyph: <Glyph name="PayPal" />,
          onPaypal: () => openUrl(PAYPAL),
          cryptoGlyph: <Glyph name="Bitcoin" />,
          onCrypto: () => setGiving('crypto'),
        }}
      />
      {giving === 'coffee' && (
        <Giving of={CoffeeDialog} onClose={close} widgetUrl={COFFEE} text={{ title: 'Buy Me a Coffee', appeal: give.appeal, intro: give.coffee, closeLabel: t().window.close }} />
      )}
      {giving === 'crypto' && <CryptoWindow onClose={close} />}
    </>
  );
}
