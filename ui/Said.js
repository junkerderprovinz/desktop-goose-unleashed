import { h } from 'vue';
import { Lexer, Tokenizer } from 'marked';

class Reader extends Tokenizer {
  // The backslashes of a Windows path are meant to be there.
  escape(src) {
    const [raw, text] = /^\\([*_`~#|[\]])/.exec(src) ?? [];
    return raw && { type: 'escape', raw, text };
  }

  // The dash of a list that is still being written would turn the line above it into a heading.
  lheading() {}
}

const TAGS = { paragraph: 'p', blockquote: 'blockquote', strong: 'strong', em: 'em', del: 'del' };

/** Quotes in quotes by the thousand are more than the stack holds. */
const DEEPEST = 100;

/** Everything goes in as text, and what has no tag here, HTML above all, stays the way it was written. */
function draw(tokens, open, depth = 0) {
  if (depth > DEEPEST) throw new RangeError('nested too deep');
  const inner = (token) => draw(token.tokens, open, depth + 1);
  const cell = (tag) => (token) => h(tag, { style: { textAlign: token.align } }, inner(token));
  const row = (tag, cells) => h('tr', cells.map(cell(tag)));
  return tokens.filter((token) => token.type !== 'space').map((token) => {
    switch (token.type) {
      case 'text': return token.tokens ? inner(token) : token.text;
      case 'escape': return token.text;
      case 'heading': return h(`h${Math.min(token.depth + 1, 4)}`, inner(token));
      case 'list': return h(token.ordered ? 'ol' : 'ul', { start: token.start || null }, draw(token.items, open, depth + 1));
      case 'list_item': return h('li', { class: token.task ? 'task' : null }, inner(token));
      case 'checkbox': return token.checked ? '☑ ' : '☐ ';
      case 'code': return h('pre', token.text);
      case 'codespan': return h('code', token.text);
      case 'br':
      case 'hr': return h(token.type);
      case 'table': return h('div', { class: 'table' }, h('table', [h('thead', row('th', token.header)), h('tbody', token.rows.map((cells) => row('td', cells)))]));
      case 'link':
      case 'image': {
        // A picture from the web would tell its server that somebody reads this.
        const words = token.type === 'link' ? draw(token.tokens, null, depth + 1) : token.text || token.href;
        if (!open) return words;
        if (!/^https?:\/\//.test(token.href)) return token.raw;
        const click = (e) => {
          e.preventDefault();
          open(token.href);
        };
        return h('a', { href: token.href, title: token.href, onClick: click }, words);
      }
      default: return TAGS[token.type] ? h(TAGS[token.type], inner(token)) : token.raw;
    }
  });
}

const read = (text) => new Lexer({ gfm: true, breaks: true, tokenizer: new Reader() }).lex(text);

function gist({ type, tokens, items, header, rows, text }) {
  if (type === 'table') return [header, ...rows].map((row) => row.map(gist).join(' ')).join('\n');
  if (items) return `\n${items.map(gist).join('\n')}\n`;
  if (tokens) return tokens.map(gist).join('');
  return ['space', 'br', 'hr'].includes(type) ? '\n' : type === 'checkbox' ? '' : text;
}

/** The text without any marks, each paragraph and each item on a line of its own. */
export function words(text) {
  try {
    return read(text).map(gist).join('\n').replace(/\s*\n\s*/g, '\n').trim();
  } catch {
    return text;
  }
}

export default function Said({ text, plain }, { emit }) {
  if (plain) return h('p', { class: 'said' }, text);
  try {
    return h('div', { class: 'said' }, draw(read(text), (url) => emit('link', url)));
  } catch {
    return h('p', { class: 'said' }, text);
  }
}
Said.props = { text: String, plain: Boolean };
Said.emits = ['link'];
